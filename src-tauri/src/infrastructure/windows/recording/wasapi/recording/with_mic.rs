use std::path::Path;

use crate::domain::{AudioSpec, LevelMeterSource, MicMode, RecordingControls, SampleFormat};

use super::super::capture_reader::drain_capture_into_f32;
use super::super::format::parse_waveformatex_to_capture_format;
use super::mix_format::get_and_prepare_mix_format;

mod meter;
mod mic_input;

const COMPONENT: &str = "wasapi";

pub(super) fn record_shared_loopback_client_to_wav_with_mic(
    client: &windows::Win32::Media::Audio::IAudioClient,
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    mic_gate_pids: Option<&[u32]>,
    controls: &RecordingControls,
    render_fmt: super::super::format::CaptureFormat,
) -> Result<(), String> {
    use std::time::Duration;

    use crate::domain::dsp::mixer::{self, Gains};
    use crate::domain::dsp::{F32Processor, Meter, SampleQueue};
    use crate::infrastructure::dsp::pipeline::AudioPipeline;

    use windows::Win32::Media::Audio::{
        eCapture, eConsole, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
        MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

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
        let mic_mix = get_and_prepare_mix_format(&mic_client, false)?;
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

    let max_mic_seconds = 5usize;
    let max_mic_samples =
        max_mic_seconds * master_spec.sample_rate_hz as usize * master_spec.channels as usize;
    let mut mic_queue = SampleQueue::new(max_mic_samples);
    let mut gains = Gains {
        render: 1.0,
        mic: 1.0,
    };

    unsafe { client.Start() }.map_err(|e| format!("render IAudioClient.Start failed: {e:?}"))?;
    crate::shared::diagnostic::debug_log::event("debug", COMPONENT, "render_client_started", &[]);
    if let Some(mic_client) = &mic_client {
        unsafe { mic_client.Start() }
            .map_err(|e| format!("mic IAudioClient.Start failed: {e:?}"))?;
        crate::shared::diagnostic::debug_log::event("debug", COMPONENT, "mic_client_started", &[]);
    }

    let mut render_buf: Vec<f32> = Vec::new();
    let mut mic_buf: Vec<f32> = Vec::new();
    let mut mic_tmp: Vec<f32> = Vec::new();
    let mut mic_converted: Vec<f32> = Vec::new();
    let mut mixed: Vec<f32> = Vec::new();

    let gate_interval = Duration::from_millis(250);
    let mut mic_gate_state = true;
    let mut last_gate_check = std::time::Instant::now()
        .checked_sub(gate_interval)
        .unwrap_or_else(std::time::Instant::now);

    let mut mic_meter = Meter::new(Duration::from_millis(100));
    let mut render_meter = Meter::new(Duration::from_millis(100));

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

        let mut any = false;
        let mut mic_pushed_samples = 0usize;

        let mic_allowed = mic_input::mic_allowed(
            mic_mode,
            mic_gate_pids,
            &mut mic_gate_state,
            &mut last_gate_check,
            gate_interval,
        );

        if mic_enabled {
            match mic_input::tick_mic(mic_input::MicTick {
                mic_capture: mic_capture.as_ref(),
                mic_in_spec,
                mic_processor: &mut mic_processor,
                mic_queue: &mut mic_queue,
                mic_buf: &mut mic_buf,
                mic_converted: &mut mic_converted,
                mic_meter: &mut mic_meter,
                controls,
                gains_mic: gains.mic,
                mic_allowed,
            })? {
                mic_input::TickControl::Continue {
                    any: mic_any,
                    mic_pushed_samples: pushed,
                } => {
                    any |= mic_any;
                    mic_pushed_samples = pushed;
                }
                mic_input::TickControl::Break => break,
            }
        }

        render_buf.clear();
        if let Err(e) = drain_capture_into_f32(&render_capture, render_fmt, &mut render_buf) {
            if controls.stop.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            return Err(e);
        }

        if controls
            .meter_enabled
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            if let Some(levels) = render_meter.update_with_gain(&render_buf, gains.render) {
                meter::emit_meter_sample(
                    controls,
                    LevelMeterSource::Output,
                    levels.ts_ms,
                    levels.rms_dbfs,
                    levels.peak_dbfs,
                );
            }
        }
        if !render_buf.is_empty() {
            any = true;
            mixed.clear();
            mixed.resize(render_buf.len(), 0.0);
            mixer::mix_into(
                &mut mixed,
                &render_buf,
                &mut mic_queue,
                &mut mic_tmp,
                gains,
                mic_enabled && mic_allowed,
            );
            pipeline.push_interleaved_f32(&mixed)?;
        } else if mic_enabled && mic_allowed && mic_queue.available() > 0 && mic_pushed_samples > 0
        {
            // When the loopback stream has no packets (e.g. silence), still write mic samples so
            // "system-mix + mic" can capture voice-only recordings.
            let out_channels = master_spec.channels as usize;
            let len = mic_pushed_samples / out_channels * out_channels;
            if len > 0 {
                mixed.clear();
                mixed.resize(len, 0.0);
                let avail = mic_queue.pop_prefix_into(&mut mixed);
                for v in mixed.iter_mut().take(avail) {
                    *v *= gains.mic;
                }
                if avail > 0 {
                    any = true;
                    pipeline.push_interleaved_f32(&mixed)?;
                }
            }
        }

        if !any {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    let _ = unsafe { client.Stop() };
    if let Some(mic_client) = &mic_client {
        let _ = unsafe { mic_client.Stop() };
    }

    pipeline.finalize()?;
    Ok(())
}
