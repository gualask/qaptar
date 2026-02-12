use std::path::Path;
use std::time::{Duration, Instant};

use crate::domain::{AudioSpec, LevelMeterSource, MicMode, RecordingControls, SampleFormat};

use super::super::capture_reader::{drain_capture_packets_into_f32, TimestampedCapturePacket};
use super::super::format::parse_waveformatex_to_capture_format;
use super::mix_format::get_and_prepare_mix_format;

mod meter;
mod mic_input;
mod sync_controller;
use self::sync_controller::SyncController;

const COMPONENT: &str = "wasapi";
const WAIT_TIMEOUT_MS: u32 = 50;
const QPC_100NS_PER_SECOND: i128 = 10_000_000;

struct EventHandle(windows::Win32::Foundation::HANDLE);

impl Drop for EventHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

fn create_auto_reset_event() -> Result<EventHandle, String> {
    use windows::Win32::System::Threading::CreateEventW;

    let handle = unsafe { CreateEventW(None, false, false, None) }
        .map_err(|e| format!("CreateEventW failed: {e:?}"))?;
    if handle.is_invalid() {
        return Err("CreateEventW returned invalid handle".to_string());
    }
    Ok(EventHandle(handle))
}

fn qpc_to_sample_index(qpc_100ns: u64, sample_rate_hz: u32, channels: usize) -> i64 {
    let frames = ((qpc_100ns as i128 * sample_rate_hz as i128) + (QPC_100NS_PER_SECOND / 2))
        / QPC_100NS_PER_SECOND;
    let samples = frames.saturating_mul(channels as i128);
    samples.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

pub(super) fn record_shared_loopback_client_to_wav_with_mic(
    client: &windows::Win32::Media::Audio::IAudioClient,
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    mic_gate_pids: Option<&[u32]>,
    controls: &RecordingControls,
    render_fmt: super::super::format::CaptureFormat,
) -> Result<(), String> {
    use crate::domain::dsp::mixer::{self, Gains};
    use crate::domain::dsp::{F32Processor, Meter, SampleQueue};
    use crate::infrastructure::dsp::pipeline::AudioPipeline;
    use windows::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
        MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    use windows::Win32::System::Threading::WaitForSingleObject;

    let master_spec = AudioSpec {
        sample_rate_hz: render_fmt.sample_rate_hz,
        channels: render_fmt.channels,
        sample_format: SampleFormat::Float32,
    };

    let channels_s = master_spec.channels.to_string();
    let sample_rate_s = master_spec.sample_rate_hz.to_string();
    let sample_format_s = format!("{:?}", master_spec.sample_format);
    let mic_mode_s = format!("{mic_mode:?}");
    crate::shared::diagnostic::debug_log::event(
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

    let mut pipeline = AudioPipeline::create(path, master_spec, out_spec)?;

    let render_capture: IAudioCaptureClient = unsafe { client.GetService() }
        .map_err(|e| format!("IAudioClient.GetService(IAudioCaptureClient) failed: {e:?}"))?;

    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(|e| format!("CoCreateInstance(MMDeviceEnumerator) failed: {e:?}"))?;

    let mic_enabled = matches!(mic_mode, MicMode::On | MicMode::Auto);
    let (mic_client, mic_capture, mic_in_spec) = if mic_enabled {
        let device = unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) }
            .map_err(|e| format!("GetDefaultAudioEndpoint(eCapture) failed: {e:?}"))?;
        let mic_client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }
            .map_err(|e| format!("Activate(IAudioClient) failed: {e:?}"))?;
        let mic_mix = get_and_prepare_mix_format(&mic_client, false, true)?;
        let mic_in_spec = unsafe { parse_waveformatex_to_capture_format(mic_mix.ptr)? };
        let mic_capture: IAudioCaptureClient = unsafe { mic_client.GetService() }.map_err(|e| {
            format!("mic IAudioClient.GetService(IAudioCaptureClient) failed: {e:?}")
        })?;
        (Some(mic_client), Some(mic_capture), Some(mic_in_spec))
    } else {
        (None, None, None)
    };

    let mut mic_processor = if let Some(mic_in_spec) = mic_in_spec {
        let mic_f32_spec = AudioSpec {
            sample_rate_hz: mic_in_spec.sample_rate_hz,
            channels: mic_in_spec.channels,
            sample_format: SampleFormat::Float32,
        };
        if mic_f32_spec.sample_rate_hz == master_spec.sample_rate_hz
            && mic_f32_spec.channels == master_spec.channels
        {
            None
        } else {
            Some(F32Processor::create(mic_f32_spec, master_spec)?)
        }
    } else {
        None
    };

    let render_event = create_auto_reset_event()?;
    unsafe { client.SetEventHandle(render_event.0) }
        .map_err(|e| format!("render IAudioClient.SetEventHandle failed: {e:?}"))?;
    let mic_event = if let Some(mic_client) = &mic_client {
        let event = create_auto_reset_event()?;
        unsafe { mic_client.SetEventHandle(event.0) }
            .map_err(|e| format!("mic IAudioClient.SetEventHandle failed: {e:?}"))?;
        Some(event)
    } else {
        None
    };

    let max_mic_seconds = 5usize;
    let out_channels = master_spec.channels as usize;
    let max_mic_samples =
        max_mic_seconds * master_spec.sample_rate_hz as usize * master_spec.channels as usize;
    let mut mic_queue = SampleQueue::new(max_mic_samples);
    let mut mic_queue_start_sample: Option<i64> = None;
    let mut mic_queue_scratch: Vec<f32> = Vec::new();
    let mut last_render_sample_index: Option<i64> = None;

    let mut gains = Gains {
        render: 1.0,
        mic: 1.0,
    };

    let mic_gate_fade_ms = 8.0f32;
    let mic_gate_step_per_frame =
        1.0f32 / ((master_spec.sample_rate_hz as f32 * mic_gate_fade_ms) / 1000.0).max(1.0);
    let mut mic_gate_mix_gain = 0.0;

    let mut render_packets: Vec<TimestampedCapturePacket> = Vec::new();
    let mut mic_packets: Vec<TimestampedCapturePacket> = Vec::new();
    let mut mic_converted: Vec<f32> = Vec::new();
    let mut mixed: Vec<f32> = Vec::new();
    let mut mic_tmp: Vec<f32> = Vec::new();
    let mut gate_step_scratch: Vec<f32> = Vec::new();
    let mut last_mic_frame: Vec<f32> = vec![0.0; out_channels];

    let gate_interval = Duration::from_millis(250);
    let mut mic_gate_state = true;
    let mut last_gate_check = Instant::now()
        .checked_sub(gate_interval)
        .unwrap_or_else(Instant::now);
    let mut last_mic_allowed = mic_enabled;

    let mic_only_chunk_samples =
        ((master_spec.sample_rate_hz as usize * out_channels * 10) / 1000).max(out_channels);
    let mut last_render_packet_at = Instant::now();

    let mut mic_dropped_samples_accum = 0usize;
    let mut mic_underflow_samples_accum = 0usize;
    let mut mic_concealed_samples_accum = 0usize;
    let mut mic_queue_high_water_samples = 0usize;
    let mut render_samples_accum = 0usize;
    let mut mic_pushed_samples_accum = 0usize;
    let mut sync_late_drop_samples_accum = 0usize;
    let mut sync_gap_samples_accum = 0usize;
    let mut sync_jitter_absorbed_samples_accum = 0usize;
    let diag_log_interval = Duration::from_secs(2);
    let mut last_diag_log = Instant::now();
    let mut sync_controller =
        SyncController::new(master_spec.sample_rate_hz, out_channels, diag_log_interval);

    let mut mic_meter = Meter::new(Duration::from_millis(100));
    let mut render_meter = Meter::new(Duration::from_millis(100));

    unsafe { client.Start() }.map_err(|e| format!("render IAudioClient.Start failed: {e:?}"))?;
    crate::shared::diagnostic::debug_log::event("debug", COMPONENT, "render_client_started", &[]);
    if let Some(mic_client) = &mic_client {
        unsafe { mic_client.Start() }
            .map_err(|e| format!("mic IAudioClient.Start failed: {e:?}"))?;
        crate::shared::diagnostic::debug_log::event("debug", COMPONENT, "mic_client_started", &[]);
    }

    while !controls.stop.load(std::sync::atomic::Ordering::Relaxed) {
        gains.render = f32::from_bits(
            controls
                .render_gain_amp_bits
                .load(std::sync::atomic::Ordering::Relaxed),
        );
        gains.mic = f32::from_bits(
            controls
                .mic_gain_amp_bits
                .load(std::sync::atomic::Ordering::Relaxed),
        );

        let mic_allowed = mic_input::mic_allowed(
            mic_mode,
            mic_gate_pids,
            &mut mic_gate_state,
            &mut last_gate_check,
            gate_interval,
        );
        if mic_allowed != last_mic_allowed {
            let from_s = if last_mic_allowed { "open" } else { "closed" };
            let to_s = if mic_allowed { "open" } else { "closed" };
            let queue_s = mic_queue.available().to_string();
            let mix_gate_s = format!("{:.4}", mic_gate_mix_gain);
            crate::shared::diagnostic::debug_log::event(
                "debug",
                COMPONENT,
                "mic_gate_state_changed",
                &[
                    ("from", from_s),
                    ("to", to_s),
                    ("queue_samples", queue_s.as_str()),
                    ("mix_gate_gain", mix_gate_s.as_str()),
                ],
            );
            if !mic_allowed {
                mic_queue.clear();
                mic_queue_start_sample = None;
            }
            last_mic_allowed = mic_allowed;
        }
        let mic_mix_active = mic_enabled && mic_allowed;

        let render_wait = unsafe { WaitForSingleObject(render_event.0, WAIT_TIMEOUT_MS) };
        let render_ready = match render_wait {
            WAIT_OBJECT_0 => true,
            WAIT_TIMEOUT => false,
            _ => {
                return Err(format!(
                    "WaitForSingleObject(render_event) failed: {render_wait:?}"
                ))
            }
        };
        let mic_ready = if mic_enabled {
            if let Some(mic_event) = &mic_event {
                let wait = unsafe { WaitForSingleObject(mic_event.0, 0) };
                match wait {
                    WAIT_OBJECT_0 => true,
                    WAIT_TIMEOUT => false,
                    _ => return Err(format!("WaitForSingleObject(mic_event) failed: {wait:?}")),
                }
            } else {
                false
            }
        } else {
            false
        };

        if mic_ready {
            mic_packets.clear();
            if let (Some(mic_capture), Some(mic_in_spec)) = (mic_capture.as_ref(), mic_in_spec) {
                if let Err(e) =
                    drain_capture_packets_into_f32(mic_capture, mic_in_spec, &mut mic_packets)
                {
                    if controls.stop.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    return Err(e);
                }
            }
            for packet in mic_packets.iter() {
                let raw_packet_index = qpc_to_sample_index(
                    packet.qpc_position_100ns,
                    master_spec.sample_rate_hz,
                    out_channels,
                );
                if let Some(offset) = sync_controller.establish_offset_from_mic(
                    last_render_sample_index,
                    raw_packet_index,
                    &mut mic_queue_start_sample,
                ) {
                    let offset_s = offset.to_string();
                    crate::shared::diagnostic::debug_log::event(
                        "debug",
                        COMPONENT,
                        "mic_sync_offset_established",
                        &[("offset_samples", offset_s.as_str())],
                    );
                }
                let packet_index = sync_controller.apply_offset(raw_packet_index);
                let mut pushed_slice: &[f32] = &packet.samples;
                if let Some(processor) = mic_processor.as_mut() {
                    mic_converted.clear();
                    processor.push(&packet.samples, &mut mic_converted)?;
                    pushed_slice = &mic_converted;
                }
                if !pushed_slice.is_empty() {
                    mic_pushed_samples_accum =
                        mic_pushed_samples_accum.saturating_add(pushed_slice.len());
                    if mic_allowed {
                        let sync = sync_controller.push_timed_packet(
                            &mut mic_queue,
                            &mut mic_queue_start_sample,
                            packet_index,
                            pushed_slice,
                            &mut mic_queue_scratch,
                        );
                        mic_dropped_samples_accum =
                            mic_dropped_samples_accum.saturating_add(sync.dropped_samples);
                        sync_gap_samples_accum =
                            sync_gap_samples_accum.saturating_add(sync.gap_samples);
                        sync_jitter_absorbed_samples_accum = sync_jitter_absorbed_samples_accum
                            .saturating_add(sync.jitter_absorbed_samples);
                    }
                    mic_queue_high_water_samples =
                        mic_queue_high_water_samples.max(mic_queue.available());
                }

                if controls
                    .meter_enabled
                    .load(std::sync::atomic::Ordering::Relaxed)
                {
                    let meter_samples = if mic_allowed { pushed_slice } else { &[] };
                    if let Some(levels) = mic_meter.update_with_gain(meter_samples, gains.mic) {
                        meter::emit_meter_sample(
                            controls,
                            LevelMeterSource::Mic,
                            levels.ts_ms,
                            levels.rms_dbfs,
                            levels.peak_dbfs,
                        );
                    }
                }
            }
        }

        render_packets.clear();
        if render_ready {
            if let Err(e) =
                drain_capture_packets_into_f32(&render_capture, render_fmt, &mut render_packets)
            {
                if controls.stop.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                return Err(e);
            }
        }

        let mut wrote_audio = false;
        for packet in render_packets.iter() {
            if packet.samples.is_empty() {
                continue;
            }
            wrote_audio = true;
            last_render_packet_at = Instant::now();
            render_samples_accum = render_samples_accum.saturating_add(packet.samples.len());
            mic_queue_high_water_samples = mic_queue_high_water_samples.max(mic_queue.available());

            if controls
                .meter_enabled
                .load(std::sync::atomic::Ordering::Relaxed)
            {
                if let Some(levels) = render_meter.update_with_gain(&packet.samples, gains.render) {
                    meter::emit_meter_sample(
                        controls,
                        LevelMeterSource::Output,
                        levels.ts_ms,
                        levels.rms_dbfs,
                        levels.peak_dbfs,
                    );
                }
            }

            let render_sample_index = qpc_to_sample_index(
                packet.qpc_position_100ns,
                master_spec.sample_rate_hz,
                out_channels,
            );
            last_render_sample_index = Some(render_sample_index);
            if let Some(offset) = sync_controller
                .establish_offset_from_render(render_sample_index, &mut mic_queue_start_sample)
            {
                let offset_s = offset.to_string();
                crate::shared::diagnostic::debug_log::event(
                    "debug",
                    COMPONENT,
                    "mic_sync_offset_established",
                    &[("offset_samples", offset_s.as_str())],
                );
            }
            let sync = sync_controller.align_queue_to_render(
                &mut mic_queue,
                &mut mic_queue_start_sample,
                render_sample_index,
                &mut mic_queue_scratch,
            );
            sync_late_drop_samples_accum =
                sync_late_drop_samples_accum.saturating_add(sync.late_drop_samples);
            sync_gap_samples_accum =
                sync_gap_samples_accum.saturating_add(sync.leading_missing_samples);

            mixed.clear();
            mixed.extend_from_slice(&packet.samples);

            let leading = sync.leading_missing_samples.min(mixed.len());
            if leading > 0 {
                for s in mixed.iter_mut().take(leading) {
                    *s *= gains.render;
                }
                gate_step_scratch.clear();
                gate_step_scratch.resize(leading, 0.0);
                mixer::apply_mic_gain_with_gate(
                    &mut gate_step_scratch,
                    gains.mic,
                    false,
                    out_channels,
                    &mut mic_gate_mix_gain,
                    mic_gate_step_per_frame,
                );
            }

            let mut tail_mix_result = mixer::MixResult::default();
            if leading < mixed.len() {
                tail_mix_result = mixer::mix_into(
                    &mut mixed[leading..],
                    &packet.samples[leading..],
                    mixer::MixMicState {
                        mic_queue: &mut mic_queue,
                        mic_tmp: &mut mic_tmp,
                        last_mic_frame: &mut last_mic_frame,
                        gains,
                        mic_enabled: mic_mix_active,
                        channels: out_channels,
                        mic_gate_gain: &mut mic_gate_mix_gain,
                        mic_gate_step_per_frame,
                    },
                );
                if tail_mix_result.mic_mixed_samples > 0 {
                    if let Some(start) = mic_queue_start_sample {
                        mic_queue_start_sample =
                            Some(start.saturating_add(tail_mix_result.mic_mixed_samples as i64));
                    }
                }
            }

            if mic_queue.available() == 0 {
                mic_queue_start_sample = None;
            }

            mic_concealed_samples_accum =
                mic_concealed_samples_accum.saturating_add(tail_mix_result.mic_concealed_samples);
            let tail_underflow = tail_mix_result
                .mic_requested_samples
                .saturating_sub(tail_mix_result.mic_mixed_samples);
            let total_underflow = leading.saturating_add(tail_underflow);
            if mic_mix_active || tail_mix_result.mic_gate_gain_end > 0.0001 {
                mic_underflow_samples_accum =
                    mic_underflow_samples_accum.saturating_add(total_underflow);
            }
            mic_queue_high_water_samples = mic_queue_high_water_samples.max(mic_queue.available());

            pipeline.push_interleaved_f32(&mixed)?;
        }

        if !wrote_audio
            && mic_mix_active
            && last_render_packet_at.elapsed() >= Duration::from_millis(40)
        {
            while mic_queue.available() >= mic_only_chunk_samples {
                mixed.clear();
                mixed.resize(mic_only_chunk_samples, 0.0);
                let popped = mic_queue.pop_prefix_into(&mut mixed);
                if popped == 0 {
                    break;
                }
                if let Some(start) = mic_queue_start_sample {
                    mic_queue_start_sample = Some(start.saturating_add(popped as i64));
                }
                if mic_queue.available() == 0 {
                    mic_queue_start_sample = None;
                }
                let written = popped / out_channels * out_channels;
                if written == 0 {
                    break;
                }
                mixer::apply_mic_gain_with_gate(
                    &mut mixed[..written],
                    gains.mic,
                    true,
                    out_channels,
                    &mut mic_gate_mix_gain,
                    mic_gate_step_per_frame,
                );
                mic_queue_high_water_samples =
                    mic_queue_high_water_samples.max(mic_queue.available());
                pipeline.push_interleaved_f32(&mixed[..written])?;
            }
        }

        if last_diag_log.elapsed() >= diag_log_interval {
            let queue_now_samples = mic_queue.available();
            let autotune = sync_controller.observe_window(
                render_samples_accum,
                queue_now_samples,
                sync_gap_samples_accum,
                sync_late_drop_samples_accum,
                &mut mic_queue_start_sample,
            );
            if autotune.offset_correction_samples != 0
                || autotune.jitter_tolerance_up_samples > 0
                || autotune.jitter_tolerance_down_samples > 0
            {
                let correction_s = autotune.offset_correction_samples.to_string();
                let tol_s = autotune.jitter_tolerance_samples.to_string();
                let target_s = autotune.target_queue_samples.to_string();
                let offset_s = autotune.offset_samples.to_string();
                let up_s = autotune.jitter_tolerance_up_samples.to_string();
                let down_s = autotune.jitter_tolerance_down_samples.to_string();
                crate::shared::diagnostic::debug_log::event(
                    "debug",
                    COMPONENT,
                    "mic_sync_autotune",
                    &[
                        ("offset_correction_samples", correction_s.as_str()),
                        ("jitter_tolerance_samples", tol_s.as_str()),
                        ("target_queue_samples", target_s.as_str()),
                        ("offset_samples", offset_s.as_str()),
                        ("jitter_tolerance_up_samples", up_s.as_str()),
                        ("jitter_tolerance_down_samples", down_s.as_str()),
                    ],
                );
            }

            if mic_dropped_samples_accum > 0
                || mic_underflow_samples_accum > 0
                || mic_queue_high_water_samples > 0
                || sync_late_drop_samples_accum > 0
                || sync_gap_samples_accum > 0
            {
                let dropped_s = mic_dropped_samples_accum.to_string();
                let underflow_s = mic_underflow_samples_accum.to_string();
                let concealed_s = mic_concealed_samples_accum.to_string();
                let highwater_s = mic_queue_high_water_samples.to_string();
                let queue_now_s = queue_now_samples.to_string();
                let mix_gate_s = format!("{:.4}", mic_gate_mix_gain);
                let render_s = render_samples_accum.to_string();
                let mic_pushed_s = mic_pushed_samples_accum.to_string();
                let sync_late_drop_s = sync_late_drop_samples_accum.to_string();
                let sync_gap_s = sync_gap_samples_accum.to_string();
                let sync_jitter_absorbed_s = sync_jitter_absorbed_samples_accum.to_string();
                let sync_offset_s = autotune.offset_samples.to_string();
                let sync_jitter_tolerance_s = autotune.jitter_tolerance_samples.to_string();
                let sync_target_queue_s = autotune.target_queue_samples.to_string();
                crate::shared::diagnostic::debug_log::event(
                    "debug",
                    COMPONENT,
                    "mic_mix_diagnostics",
                    &[
                        ("dropped_samples", dropped_s.as_str()),
                        ("underflow_samples", underflow_s.as_str()),
                        ("concealed_samples", concealed_s.as_str()),
                        ("queue_high_water_samples", highwater_s.as_str()),
                        ("queue_now_samples", queue_now_s.as_str()),
                        ("mix_gate_gain", mix_gate_s.as_str()),
                        ("render_samples", render_s.as_str()),
                        ("mic_pushed_samples", mic_pushed_s.as_str()),
                        ("sync_late_drop_samples", sync_late_drop_s.as_str()),
                        ("sync_gap_samples", sync_gap_s.as_str()),
                        (
                            "sync_jitter_absorbed_samples",
                            sync_jitter_absorbed_s.as_str(),
                        ),
                        (
                            "sync_jitter_tolerance_samples",
                            sync_jitter_tolerance_s.as_str(),
                        ),
                        ("sync_target_queue_samples", sync_target_queue_s.as_str()),
                        ("sync_offset_samples", sync_offset_s.as_str()),
                    ],
                );
            }

            mic_dropped_samples_accum = 0;
            mic_underflow_samples_accum = 0;
            mic_concealed_samples_accum = 0;
            mic_queue_high_water_samples = mic_queue.available();
            render_samples_accum = 0;
            mic_pushed_samples_accum = 0;
            sync_late_drop_samples_accum = 0;
            sync_gap_samples_accum = 0;
            sync_jitter_absorbed_samples_accum = 0;
            last_diag_log = Instant::now();
        }
    }

    let _ = unsafe { client.Stop() };
    if let Some(mic_client) = &mic_client {
        let _ = unsafe { mic_client.Stop() };
    }

    pipeline.finalize()?;
    Ok(())
}
