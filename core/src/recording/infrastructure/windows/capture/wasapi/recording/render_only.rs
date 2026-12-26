use crate::recording::domain::{LevelMeterSample, LevelMeterSource, RecordingControls};
use crate::shared::audio::{AudioSpec, SampleFormat};

use super::super::capture_reader::drain_capture_into_f32;
use super::RecordingRequest;
use super::event_handle::AutoResetEvent;

const COMPONENT: &str = "wasapi";
const WAIT_TIMEOUT_MS: u32 = 50;

/// Emits output meter updates when enabled.
fn emit_output_meter(
    controls: &RecordingControls,
    meter: &mut crate::shared::audio::dsp::Meter,
    samples: &[f32],
) {
    if !controls
        .meter_enabled
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        return;
    }

    let Some(levels) = meter.update(samples) else {
        return;
    };

    let Some(cb) = controls.on_level_meter.as_ref() else {
        return;
    };

    cb(LevelMeterSample {
        source: LevelMeterSource::Output,
        ts_ms: levels.ts_ms,
        rms_dbfs: levels.rms_dbfs,
        peak_dbfs: levels.peak_dbfs,
    });
}

/// Records render loopback only (no microphone path).
pub(super) fn record_render_only_to_wav(
    client: &windows::Win32::Media::Audio::IAudioClient,
    request: RecordingRequest<'_>,
    render_fmt: super::super::format::CaptureFormat,
) -> Result<(), String> {
    use std::time::Duration;

    use crate::recording::infrastructure::pipeline::AudioPipeline;
    use crate::shared::audio::dsp::Meter;
    use windows::Win32::Media::Audio::IAudioCaptureClient;

    let master_spec = AudioSpec {
        sample_rate_hz: render_fmt.sample_rate_hz,
        channels: render_fmt.channels,
        sample_format: SampleFormat::Float32,
    };

    let channels_s = master_spec.channels.to_string();
    let sample_rate_s = master_spec.sample_rate_hz.to_string();
    let sample_format_s = format!("{:?}", master_spec.sample_format);
    crate::recording::application::DEBUG_LOG.event(
        "debug",
        COMPONENT,
        "render_only_init",
        &[
            ("channels", channels_s.as_str()),
            ("sample_rate_hz", sample_rate_s.as_str()),
            ("sample_format", sample_format_s.as_str()),
        ],
    );

    let capture_client: IAudioCaptureClient = unsafe { client.GetService() }
        .map_err(|e| format!("IAudioClient.GetService(IAudioCaptureClient) failed: {e:?}"))?;
    let render_event = AutoResetEvent::create()?;
    unsafe { client.SetEventHandle(render_event.raw()) }
        .map_err(|e| format!("render IAudioClient.SetEventHandle failed: {e:?}"))?;

    let mut pipeline = AudioPipeline::create(request.path, master_spec, request.out_spec)?;

    crate::recording::application::DEBUG_LOG.event(
        "debug",
        COMPONENT,
        "render_client_starting",
        &[],
    );
    unsafe { client.Start() }.map_err(|e| format!("IAudioClient.Start failed: {e:?}"))?;
    crate::recording::application::DEBUG_LOG.event(
        "debug",
        COMPONENT,
        "render_client_started",
        &[],
    );

    (request.controls.on_started)();
    let mut tmp: Vec<f32> = Vec::new();
    let mut render_meter = Meter::new(Duration::from_millis(100));
    while !request
        .controls
        .stop
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        // Event-driven wakeup from WASAPI callback mode.
        let render_ready = render_event.wait(WAIT_TIMEOUT_MS, "render_event")?;
        if !render_ready {
            continue;
        }

        let render_gain = f32::from_bits(
            request
                .controls
                .render_gain_amp_bits
                .load(std::sync::atomic::Ordering::Relaxed),
        );
        tmp.clear();
        if let Err(e) = drain_capture_into_f32(&capture_client, render_fmt, &mut tmp) {
            if request
                .controls
                .stop
                .load(std::sync::atomic::Ordering::Relaxed)
            {
                break;
            }
            return Err(e);
        }

        if render_gain != 1.0 {
            for s in tmp.iter_mut() {
                *s *= render_gain;
            }
        }

        emit_output_meter(request.controls, &mut render_meter, &tmp);

        if tmp.is_empty() {
            continue;
        }
        // Push into the output pipeline (resample/downmix/encode path).
        pipeline.push_interleaved_f32(&tmp)?;
    }

    let _ = unsafe { client.Stop() };
    pipeline.finalize()?;
    Ok(())
}
