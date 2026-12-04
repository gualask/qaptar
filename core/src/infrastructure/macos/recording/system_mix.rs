use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, SyncSender};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::Sample;

use crate::features::recording::domain::{
    LevelMeterSample, LevelMeterSource, MicMode, RecordingControls,
};
use crate::infrastructure::dsp::pipeline::AudioPipeline;
use crate::shared::audio::dsp::{mixer, SampleQueue};
use crate::shared::audio::{AudioSpec, SampleFormat};

const COMPONENT: &str = "macos_core_audio";
const CAPTURE_CHANNEL_CAPACITY: usize = 16;
const RECV_TIMEOUT: Duration = Duration::from_millis(100);
const MIC_QUEUE_SECONDS: usize = 5;

struct MicCapture {
    stream: cpal::Stream,
    channels: usize,
}

pub fn record_system_mix_to_wav(
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    render_device_id: Option<&str>,
    controls: &RecordingControls,
) -> Result<(), String> {
    if render_device_id.is_some() {
        crate::shared::kernel::diagnostic::debug_log::event(
            "warn",
            COMPONENT,
            "render_device_ignored",
            &[],
        );
    }

    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "no default macOS output device available".to_string())?;
    let supported_config = device
        .default_output_config()
        .map_err(|e| format!("default_output_config failed: {e}"))?;
    let sample_format = supported_config.sample_format();
    let requested_stream_config = supported_config.config();

    let (system_tx, system_rx) = mpsc::sync_channel(CAPTURE_CHANNEL_CAPACITY);
    let (mic_tx, mic_rx) = mpsc::sync_channel(CAPTURE_CHANNEL_CAPACITY);
    let (error_tx, error_rx) = mpsc::sync_channel(2);
    let mut stream =
        super::core_audio_tap::CoreAudioLoopbackStream::new(&requested_stream_config, system_tx)?;
    let stream_config = stream.stream_config();
    let input_spec = AudioSpec {
        sample_rate_hz: stream_config.sample_rate,
        channels: stream_config.channels,
        sample_format: SampleFormat::Float32,
    };

    let channels_s = input_spec.channels.to_string();
    let sample_rate_s = input_spec.sample_rate_hz.to_string();
    let sample_format_s = format!("{sample_format:?}");
    crate::shared::kernel::diagnostic::debug_log::event(
        "info",
        COMPONENT,
        "system_mix_init",
        &[
            ("channels", channels_s.as_str()),
            ("sample_rate_hz", sample_rate_s.as_str()),
            ("cpal_sample_format", sample_format_s.as_str()),
        ],
    );

    let mic_capture = build_mic_stream(&host, input_spec, mic_mode, mic_tx, error_tx.clone())?;
    let mut pipeline = AudioPipeline::create(path, input_spec, out_spec)?;
    let mut output_meter = crate::shared::audio::dsp::Meter::new(Duration::from_millis(100));
    let mut mic_meter = crate::shared::audio::dsp::Meter::new(Duration::from_millis(100));
    let out_channels = input_spec.channels as usize;
    let max_mic_samples = MIC_QUEUE_SECONDS
        .saturating_mul(input_spec.sample_rate_hz as usize)
        .saturating_mul(out_channels);
    let mut mic_queue = SampleQueue::new(max_mic_samples);
    let mut mic_mapped = Vec::new();
    let mut mixed = Vec::new();
    let mut mic_tmp = Vec::new();
    let mut last_mic_frame = vec![0.0; out_channels];
    let mut mic_gate_gain = 0.0f32;
    let mic_gate_step_per_frame =
        1.0f32 / ((input_spec.sample_rate_hz as f32 * 8.0f32) / 1000.0).max(1.0);
    let mic_enabled = mic_capture.is_some();
    let mut written_samples = 0usize;

    let capture_result = (|| -> Result<(), String> {
        // Start the microphone before the loopback aggregate: starting the mic
        // AudioUnit while the aggregate's HAL IO is spinning up deadlocks inside
        // HALB_IOThread::_WaitForState (CoreAudio client-framework race).
        if let Some(mic_capture) = mic_capture.as_ref() {
            mic_capture
                .stream
                .play()
                .map_err(|e| format!("macOS microphone stream play failed: {e}"))?;
        }
        stream.play()?;

        // Discard mic audio captured before the loopback delivered anything, so the
        // mic head start doesn't become a constant mix misalignment.
        while mic_rx.try_recv().is_ok() {}

        while !controls.stop.load(Ordering::Relaxed) {
            if let Ok(err) = error_rx.try_recv() {
                return Err(err);
            }

            if let Some(mic_capture) = mic_capture.as_ref() {
                drain_mic_blocks(
                    &mic_rx,
                    mic_capture.channels,
                    out_channels,
                    controls,
                    &mut mic_queue,
                    &mut mic_mapped,
                    &mut mic_meter,
                )?;
            }

            let render_block = match system_rx.recv_timeout(RECV_TIMEOUT) {
                Ok(block) => {
                    if !block.len().is_multiple_of(out_channels) {
                        return Err(
                            "macOS loopback block is not aligned to whole frames".to_string()
                        );
                    }
                    block
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    // The tap goes quiet when no process is rendering audio, so a
                    // mic-only session would otherwise never write anything. Feed the
                    // mixer a silent render block sized to the queued mic audio; the
                    // mic capture rate paces the writes.
                    if !mic_enabled {
                        continue;
                    }
                    let mic_samples = mic_queue.available() / out_channels * out_channels;
                    if mic_samples == 0 {
                        continue;
                    }
                    vec![0.0; mic_samples]
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    if controls.stop.load(Ordering::Relaxed) {
                        break;
                    }
                    return Err("macOS loopback stream disconnected".to_string());
                }
            };

            if let Some(mic_capture) = mic_capture.as_ref() {
                drain_mic_blocks(
                    &mic_rx,
                    mic_capture.channels,
                    out_channels,
                    controls,
                    &mut mic_queue,
                    &mut mic_mapped,
                    &mut mic_meter,
                )?;
            }

            let render_gain = f32::from_bits(controls.render_gain_amp_bits.load(Ordering::Relaxed));
            let mic_gain = f32::from_bits(controls.mic_gain_amp_bits.load(Ordering::Relaxed));
            mixed.clear();
            mixed.resize(render_block.len(), 0.0);
            mixer::mix_into(
                &mut mixed,
                &render_block,
                mixer::MixMicState {
                    mic_queue: &mut mic_queue,
                    mic_tmp: &mut mic_tmp,
                    last_mic_frame: &mut last_mic_frame,
                    gains: mixer::Gains {
                        render: render_gain,
                        mic: mic_gain,
                    },
                    mic_enabled,
                    channels: out_channels,
                    mic_gate_gain: &mut mic_gate_gain,
                    mic_gate_step_per_frame,
                },
            );

            emit_output_meter(controls, &mut output_meter, &mixed);
            pipeline.push_interleaved_f32(&mixed)?;
            written_samples = written_samples.saturating_add(mixed.len());
        }

        Ok(())
    })();

    let loopback_stats = stream.stats();
    drop(stream);
    drop(mic_capture);

    let capture_result = capture_result.and_then(|()| {
        if written_samples == 0 {
            return Err(format!(
                "macOS system mix produced no audio frames (callbacks={}, callback_samples={})",
                loopback_stats.callbacks, loopback_stats.callback_samples,
            ));
        }
        Ok(())
    });

    if let Err(e) = capture_result {
        // Dropping the pipeline patches the WAV header sizes so any partial audio
        // stays playable; a file with no audio at all is just noise on disk.
        drop(pipeline);
        if written_samples == 0 {
            let _ = std::fs::remove_file(path);
        }
        return Err(e);
    }

    pipeline.finalize()?;
    Ok(())
}

fn build_mic_stream(
    host: &cpal::Host,
    master_spec: AudioSpec,
    mic_mode: MicMode,
    mic_tx: SyncSender<Vec<f32>>,
    error_tx: SyncSender<String>,
) -> Result<Option<MicCapture>, String> {
    if mic_mode == MicMode::Off {
        return Ok(None);
    }

    let device = host.default_input_device().ok_or_else(|| {
        "microphone capture requested but no default macOS input device available".to_string()
    })?;
    let supported_config = choose_mic_config(&device, master_spec.sample_rate_hz)?;
    let sample_format = supported_config.sample_format();
    let stream_config = supported_config.config();
    let mic_spec = AudioSpec {
        sample_rate_hz: stream_config.sample_rate,
        channels: stream_config.channels,
        sample_format: SampleFormat::Float32,
    };

    let channels_s = mic_spec.channels.to_string();
    let sample_rate_s = mic_spec.sample_rate_hz.to_string();
    let sample_format_s = format!("{sample_format:?}");
    let mic_mode_s = format!("{mic_mode:?}");
    crate::shared::kernel::diagnostic::debug_log::event(
        "info",
        COMPONENT,
        "microphone_init",
        &[
            ("channels", channels_s.as_str()),
            ("sample_rate_hz", sample_rate_s.as_str()),
            ("cpal_sample_format", sample_format_s.as_str()),
            ("mic_mode", mic_mode_s.as_str()),
        ],
    );

    let stream = build_input_stream_for_format(
        &device,
        &stream_config,
        sample_format,
        mic_tx,
        error_tx,
        "microphone",
    )?;
    Ok(Some(MicCapture {
        stream,
        channels: mic_spec.channels as usize,
    }))
}

pub(super) fn choose_mic_config(
    device: &cpal::Device,
    target_sample_rate: u32,
) -> Result<cpal::SupportedStreamConfig, String> {
    let mut best: Option<(u8, cpal::SupportedStreamConfig)> = None;
    let configs = device
        .supported_input_configs()
        .map_err(|e| format!("microphone supported_input_configs failed: {e}"))?;

    for range in configs {
        let rank = sample_format_rank(range.sample_format());
        let Some(config) = range.try_with_sample_rate(target_sample_rate) else {
            continue;
        };
        if best.as_ref().is_none_or(|(best_rank, _)| rank > *best_rank) {
            best = Some((rank, config));
        }
    }

    best.map(|(_, config)| config).ok_or_else(|| {
        format!(
            "default macOS microphone does not support the system output sample rate ({target_sample_rate} Hz)"
        )
    })
}

fn sample_format_rank(format: cpal::SampleFormat) -> u8 {
    match format {
        cpal::SampleFormat::F32 => 100,
        cpal::SampleFormat::F64 => 90,
        cpal::SampleFormat::I16 | cpal::SampleFormat::U16 => 80,
        cpal::SampleFormat::I24 | cpal::SampleFormat::U24 => 70,
        cpal::SampleFormat::I32 | cpal::SampleFormat::U32 => 60,
        cpal::SampleFormat::I8 | cpal::SampleFormat::U8 => 50,
        cpal::SampleFormat::I64 | cpal::SampleFormat::U64 => 40,
        _ => 0,
    }
}

fn build_input_stream_for_format(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    sample_format: cpal::SampleFormat,
    audio_tx: SyncSender<Vec<f32>>,
    error_tx: SyncSender<String>,
    label: &'static str,
) -> Result<cpal::Stream, String> {
    match sample_format {
        cpal::SampleFormat::F32 => {
            build_input_stream_typed::<f32>(device, config, audio_tx, error_tx, label, "f32")
        }
        cpal::SampleFormat::F64 => {
            build_input_stream_typed::<f64>(device, config, audio_tx, error_tx, label, "f64")
        }
        cpal::SampleFormat::I8 => {
            build_input_stream_typed::<i8>(device, config, audio_tx, error_tx, label, "i8")
        }
        cpal::SampleFormat::I16 => {
            build_input_stream_typed::<i16>(device, config, audio_tx, error_tx, label, "i16")
        }
        cpal::SampleFormat::I24 => {
            build_input_stream_typed::<cpal::I24>(device, config, audio_tx, error_tx, label, "i24")
        }
        cpal::SampleFormat::I32 => {
            build_input_stream_typed::<i32>(device, config, audio_tx, error_tx, label, "i32")
        }
        cpal::SampleFormat::I64 => {
            build_input_stream_typed::<i64>(device, config, audio_tx, error_tx, label, "i64")
        }
        cpal::SampleFormat::U8 => {
            build_input_stream_typed::<u8>(device, config, audio_tx, error_tx, label, "u8")
        }
        cpal::SampleFormat::U16 => {
            build_input_stream_typed::<u16>(device, config, audio_tx, error_tx, label, "u16")
        }
        cpal::SampleFormat::U24 => {
            build_input_stream_typed::<cpal::U24>(device, config, audio_tx, error_tx, label, "u24")
        }
        cpal::SampleFormat::U32 => {
            build_input_stream_typed::<u32>(device, config, audio_tx, error_tx, label, "u32")
        }
        cpal::SampleFormat::U64 => {
            build_input_stream_typed::<u64>(device, config, audio_tx, error_tx, label, "u64")
        }
        other => Err(format!(
            "unsupported macOS {label} sample format for recording: {other:?}"
        )),
    }
}

fn build_input_stream_typed<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    audio_tx: SyncSender<Vec<f32>>,
    error_tx: SyncSender<String>,
    label: &'static str,
    format_label: &'static str,
) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + Copy,
    f32: cpal::FromSample<T>,
{
    let error_callback = move |err| {
        let _ = error_tx.try_send(format!("macOS {label} stream error: {err}"));
    };

    device
        .build_input_stream(
            *config,
            move |data: &[T], _| {
                send_capture_block(&audio_tx, data.iter().map(|&v| f32::from_sample(v)));
            },
            error_callback,
            None,
        )
        .map_err(|e| format!("build_input_stream({label}, {format_label}) failed: {e}"))
}

fn send_capture_block<I>(tx: &SyncSender<Vec<f32>>, samples: I)
where
    I: IntoIterator<Item = f32>,
{
    let block: Vec<f32> = samples.into_iter().collect();
    if block.is_empty() {
        return;
    }
    let _ = tx.try_send(block);
}

fn drain_mic_blocks(
    mic_rx: &mpsc::Receiver<Vec<f32>>,
    mic_channels: usize,
    out_channels: usize,
    controls: &RecordingControls,
    mic_queue: &mut SampleQueue,
    mic_mapped: &mut Vec<f32>,
    mic_meter: &mut crate::shared::audio::dsp::Meter,
) -> Result<(), String> {
    while let Ok(block) = mic_rx.try_recv() {
        append_channel_mapped_interleaved(mic_mapped, &block, mic_channels, out_channels)?;
        let mic_gain = f32::from_bits(controls.mic_gain_amp_bits.load(Ordering::Relaxed));
        emit_mic_meter(controls, mic_meter, mic_gain, mic_mapped);
        mic_queue.push_slice(mic_mapped);
    }
    Ok(())
}

fn append_channel_mapped_interleaved(
    out: &mut Vec<f32>,
    input: &[f32],
    in_channels: usize,
    out_channels: usize,
) -> Result<(), String> {
    if in_channels == 0 || out_channels == 0 {
        return Err("invalid macOS microphone channel count".to_string());
    }
    if !input.len().is_multiple_of(in_channels) {
        return Err("macOS microphone block is not aligned to whole frames".to_string());
    }

    out.clear();
    let frames = input.len() / in_channels;
    out.reserve(frames.saturating_mul(out_channels));

    for frame in 0..frames {
        let base = frame * in_channels;
        if in_channels == out_channels {
            out.extend_from_slice(&input[base..base + in_channels]);
        } else if out_channels == 1 {
            let sum: f32 = input[base..base + in_channels].iter().sum();
            out.push(sum / in_channels as f32);
        } else if in_channels == 1 {
            out.extend(std::iter::repeat_n(input[base], out_channels));
        } else {
            for ch in 0..out_channels {
                out.push(input[base + ch.min(in_channels - 1)]);
            }
        }
    }

    Ok(())
}

fn emit_output_meter(
    controls: &RecordingControls,
    meter: &mut crate::shared::audio::dsp::Meter,
    samples: &[f32],
) {
    if !controls.meter_enabled.load(Ordering::Relaxed) {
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

fn emit_mic_meter(
    controls: &RecordingControls,
    meter: &mut crate::shared::audio::dsp::Meter,
    mic_gain: f32,
    samples: &[f32],
) {
    if !controls.meter_enabled.load(Ordering::Relaxed) {
        return;
    }

    let Some(levels) = meter.update_with_gain(samples, mic_gain) else {
        return;
    };

    let Some(cb) = controls.on_level_meter.as_ref() else {
        return;
    };

    cb(LevelMeterSample {
        source: LevelMeterSource::Mic,
        ts_ms: levels.ts_ms,
        rms_dbfs: levels.rms_dbfs,
        peak_dbfs: levels.peak_dbfs,
    });
}
