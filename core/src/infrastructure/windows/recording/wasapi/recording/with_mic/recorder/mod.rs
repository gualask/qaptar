use std::time::{Duration, Instant};

use crate::features::recording::domain::{MicMode, RecordingControls};
use crate::infrastructure::dsp::pipeline::AudioPipeline;
use crate::shared::audio::dsp::mixer::Gains;
use crate::shared::audio::dsp::Meter;
use crate::shared::audio::{AudioSpec, SampleFormat};

use super::super::super::capture_reader::TimestampedCapturePacket;
use super::super::super::format::CaptureFormat;
use super::super::event_handle::AutoResetEvent;
use super::super::event_handle::WaitAny;
use super::super::RecordingRequest;
use super::diagnostics::MixDiagnostics;
use super::gate_runtime::MicGateRuntime;
use super::mic_chain::{self, MicInputChain};
use super::sync_controller::{MicQueueTimeline, SyncController};

mod mic_path;
mod render_path;

const COMPONENT: &str = "wasapi";
const WAIT_TIMEOUT_MS: u32 = 50;
const QPC_100NS_PER_SECOND: i128 = 10_000_000;
const DIAG_LOG_INTERVAL: Duration = Duration::from_secs(2);
const RENDER_SILENCE_DETECT_SECONDS: usize = 2;
const RENDER_STREAM_ALL_ZERO_TAG: &str = "render_stream_all_zero";

/// Stateful mic+render recorder loop.
///
/// Owns all runtime buffers, sync state and gain/gate state for a recording session.
pub(super) struct Recorder<'a> {
    controls: &'a RecordingControls,
    mic_mode: MicMode,
    mic_gate_pids: Option<&'a [u32]>,
    mic_enabled: bool,
    master_spec: AudioSpec,
    out_channels: usize,
    render_fmt: CaptureFormat,
    render_capture: windows::Win32::Media::Audio::IAudioCaptureClient,
    render_event: AutoResetEvent,
    mic_chain: Option<MicInputChain>,
    pipeline: AudioPipeline,
    gains: Gains,
    mic_gate_mix_gain: f32,
    mic_gate_step_per_frame: f32,
    mic_gate_runtime: MicGateRuntime,
    mic_only_chunk_samples: usize,
    last_render_packet_at: Instant,
    mic_timeline: MicQueueTimeline,
    last_render_sample_index: Option<i64>,
    render_packets: Vec<TimestampedCapturePacket>,
    mic_packets: Vec<TimestampedCapturePacket>,
    mic_converted: Vec<f32>,
    mixed: Vec<f32>,
    mic_tmp: Vec<f32>,
    gate_step_scratch: Vec<f32>,
    last_mic_frame: Vec<f32>,
    sync_controller: SyncController,
    diagnostics: MixDiagnostics,
    mic_meter: Meter,
    render_meter: Meter,
    total_render_samples: usize,
    total_render_non_silent_samples: usize,
}

impl<'a> Recorder<'a> {
    /// Builds recorder state from an initialized render loopback client.
    pub(super) fn new(
        client: &windows::Win32::Media::Audio::IAudioClient,
        request: RecordingRequest<'a>,
        render_fmt: CaptureFormat,
    ) -> Result<Self, String> {
        let master_spec = AudioSpec {
            sample_rate_hz: render_fmt.sample_rate_hz,
            channels: render_fmt.channels,
            sample_format: SampleFormat::Float32,
        };
        log_with_mic_init(&master_spec, request.mic_mode);

        let pipeline = AudioPipeline::create(request.path, master_spec, request.out_spec)?;
        let render_capture = unsafe { client.GetService() }
            .map_err(|e| format!("IAudioClient.GetService(IAudioCaptureClient) failed: {e:?}"))?;

        let render_event = AutoResetEvent::create()?;
        unsafe { client.SetEventHandle(render_event.raw()) }
            .map_err(|e| format!("render IAudioClient.SetEventHandle failed: {e:?}"))?;

        let mic_enabled = matches!(request.mic_mode, MicMode::On | MicMode::Auto);
        let mic_chain = if mic_enabled {
            Some(mic_chain::create(&master_spec)?)
        } else {
            None
        };

        // Mic queue is capped to prevent unbounded growth when render packets are sparse.
        let out_channels = master_spec.channels as usize;
        let max_mic_samples = 5usize * master_spec.sample_rate_hz as usize * out_channels;
        let mic_timeline = MicQueueTimeline::new(max_mic_samples);
        let mic_only_chunk_samples =
            ((master_spec.sample_rate_hz as usize * out_channels * 10) / 1000).max(out_channels);
        let mic_gate_step_per_frame =
            1.0f32 / ((master_spec.sample_rate_hz as f32 * 8.0f32) / 1000.0).max(1.0);

        Ok(Self {
            controls: request.controls,
            mic_mode: request.mic_mode,
            mic_gate_pids: request.mic_gate_pids,
            mic_enabled,
            master_spec,
            out_channels,
            render_fmt,
            render_capture,
            render_event,
            mic_chain,
            pipeline,
            gains: Gains {
                render: 1.0,
                mic: 1.0,
            },
            mic_gate_mix_gain: 0.0,
            mic_gate_step_per_frame,
            mic_gate_runtime: MicGateRuntime::new(mic_enabled, Duration::from_millis(250)),
            mic_only_chunk_samples,
            last_render_packet_at: Instant::now(),
            mic_timeline,
            last_render_sample_index: None,
            render_packets: Vec::new(),
            mic_packets: Vec::new(),
            mic_converted: Vec::new(),
            mixed: Vec::new(),
            mic_tmp: Vec::new(),
            gate_step_scratch: Vec::new(),
            last_mic_frame: vec![0.0; out_channels],
            sync_controller: SyncController::new(
                master_spec.sample_rate_hz,
                out_channels,
                DIAG_LOG_INTERVAL,
            ),
            diagnostics: MixDiagnostics::new(DIAG_LOG_INTERVAL),
            mic_meter: Meter::new(Duration::from_millis(100)),
            render_meter: Meter::new(Duration::from_millis(100)),
            total_render_samples: 0,
            total_render_non_silent_samples: 0,
        })
    }

    /// Runs the recording loop until stop is requested.
    pub(super) fn record(
        mut self,
        client: &windows::Win32::Media::Audio::IAudioClient,
    ) -> Result<(), String> {
        self.start_clients(client)?;

        while !self
            .controls
            .stop
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            self.refresh_gains();

            let mic_allowed = self.mic_gate_runtime.update(
                self.mic_mode,
                self.mic_gate_pids,
                &mut self.mic_timeline,
                self.mic_gate_mix_gain,
            );
            let mic_mix_active = self.mic_enabled && mic_allowed;

            let (render_ready, mic_ready) = self.wait_ready_events()?;

            if mic_ready {
                self.capture_mic_packets(mic_allowed)?;
            }
            let wrote_audio = self.mix_render_packets(render_ready, mic_mix_active)?;
            if !wrote_audio {
                self.flush_mic_only_chunks(mic_mix_active)?;
            }

            self.diagnostics.maybe_emit(
                &mut self.sync_controller,
                &mut self.mic_timeline,
                self.mic_gate_mix_gain,
            );

            let silence_threshold_samples =
                self.master_spec
                    .sample_rate_hz
                    .saturating_mul(self.out_channels as u32) as usize
                    * RENDER_SILENCE_DETECT_SECONDS;
            if self.total_render_samples >= silence_threshold_samples
                && self.total_render_non_silent_samples == 0
                && !self
                    .controls
                    .stop
                    .load(std::sync::atomic::Ordering::Relaxed)
            {
                let total_s = self.total_render_samples.to_string();
                let threshold_s = silence_threshold_samples.to_string();
                crate::shared::kernel::diagnostic::debug_log::event(
                    "debug",
                    COMPONENT,
                    "render_stream_all_zero_detected",
                    &[
                        ("total_render_samples", total_s.as_str()),
                        ("threshold_samples", threshold_s.as_str()),
                    ],
                );
                self.stop_clients(client);
                return Err(RENDER_STREAM_ALL_ZERO_TAG.to_string());
            }
        }

        self.stop_clients(client);
        self.pipeline.finalize()?;
        Ok(())
    }

    /// Starts render client and optional mic client.
    fn start_clients(
        &self,
        client: &windows::Win32::Media::Audio::IAudioClient,
    ) -> Result<(), String> {
        unsafe { client.Start() }
            .map_err(|e| format!("render IAudioClient.Start failed: {e:?}"))?;
        crate::shared::kernel::diagnostic::debug_log::event(
            "debug",
            COMPONENT,
            "render_client_started",
            &[],
        );
        if let Some(mic_chain) = &self.mic_chain {
            unsafe { mic_chain.client.Start() }
                .map_err(|e| format!("mic IAudioClient.Start failed: {e:?}"))?;
            crate::shared::kernel::diagnostic::debug_log::event(
                "debug",
                COMPONENT,
                "mic_client_started",
                &[],
            );
        }
        Ok(())
    }

    /// Stops render client and optional mic client.
    fn stop_clients(&self, client: &windows::Win32::Media::Audio::IAudioClient) {
        let _ = unsafe { client.Stop() };
        if let Some(mic_chain) = &self.mic_chain {
            let _ = unsafe { mic_chain.client.Stop() };
        }
    }

    /// Reads latest render/mic gain controls.
    fn refresh_gains(&mut self) {
        self.gains.render = f32::from_bits(
            self.controls
                .render_gain_amp_bits
                .load(std::sync::atomic::Ordering::Relaxed),
        );
        self.gains.mic = f32::from_bits(
            self.controls
                .mic_gain_amp_bits
                .load(std::sync::atomic::Ordering::Relaxed),
        );
    }

    /// Waits for either render or mic capture wakeups (whichever happens first).
    ///
    /// This avoids starving mic capture when render is silent or events are sparse.
    fn wait_ready_events(&self) -> Result<(bool, bool), String> {
        if !self.mic_enabled {
            let render_ready = self.render_event.wait(WAIT_TIMEOUT_MS, "render_event")?;
            return Ok((render_ready, false));
        }
        let Some(mic_chain) = self.mic_chain.as_ref() else {
            let render_ready = self.render_event.wait(WAIT_TIMEOUT_MS, "render_event")?;
            return Ok((render_ready, false));
        };

        match AutoResetEvent::wait_any(
            &self.render_event,
            &mic_chain.event,
            WAIT_TIMEOUT_MS,
            "render_or_mic_event",
        )? {
            WaitAny::Timeout => Ok((false, false)),
            WaitAny::First => {
                // Render signaled; also opportunistically poll mic (0ms) to avoid delaying it.
                let mic_ready = mic_chain.event.wait(0, "mic_event")?;
                Ok((true, mic_ready))
            }
            WaitAny::Second => {
                // Mic signaled; also opportunistically poll render (0ms) to avoid delaying it.
                let render_ready = self.render_event.wait(0, "render_event")?;
                Ok((render_ready, true))
            }
        }
    }
}

/// Converts QPC position (100ns units) into interleaved sample index.
fn qpc_to_sample_index(qpc_100ns: u64, sample_rate_hz: u32, channels: usize) -> i64 {
    let frames = ((qpc_100ns as i128 * sample_rate_hz as i128) + (QPC_100NS_PER_SECOND / 2))
        / QPC_100NS_PER_SECOND;
    let samples = frames.saturating_mul(channels as i128);
    samples.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

/// Logs initial render master format and mic mode for the session.
fn log_with_mic_init(master_spec: &AudioSpec, mic_mode: MicMode) {
    let channels_s = master_spec.channels.to_string();
    let sample_rate_s = master_spec.sample_rate_hz.to_string();
    let sample_format_s = format!("{:?}", master_spec.sample_format);
    let mic_mode_s = format!("{mic_mode:?}");
    crate::shared::kernel::diagnostic::debug_log::event(
        "debug",
        COMPONENT,
        "with_mic_init",
        &[
            ("channels", channels_s.as_str()),
            ("sample_rate_hz", sample_rate_s.as_str()),
            ("sample_format", sample_format_s.as_str()),
            ("mic_mode", mic_mode_s.as_str()),
        ],
    );
}

/// Logs the first established mic/render sync offset.
fn log_mic_sync_offset_established(offset_samples: i64) {
    let offset_s = offset_samples.to_string();
    crate::shared::kernel::diagnostic::debug_log::event(
        "debug",
        COMPONENT,
        "mic_sync_offset_established",
        &[("offset_samples", offset_s.as_str())],
    );
}
