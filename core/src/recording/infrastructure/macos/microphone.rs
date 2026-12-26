//! The microphone of a recording: its stream, opened at the tap's
//! rate, and what it reports while it runs.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::SyncSender;

use cpal::Sample;
use cpal::traits::{DeviceTrait, HostTrait};

use crate::recording::domain::{LevelMeterSample, LevelMeterSource, MicMode, RecordingControls};
use crate::shared::audio::dsp::{Meter, SampleQueue, channel_map};
use crate::shared::audio::{AudioSpec, SampleFormat};

use super::capture::{COMPONENT, METER_INTERVAL};
use super::capture_ring::{CaptureReader, CaptureWriter, capture_ring};

const MIC_RING_SECONDS: usize = 2;

pub(super) struct MicCapture {
    pub(super) stream: cpal::Stream,
    pub(super) reader: CaptureReader,
    channels: usize,
    block: Vec<f32>,
    mapped: Vec<f32>,
    meter: Meter,
}

impl MicCapture {
    /// Moves what the microphone captured into `queue`, as frames of
    /// `out_channels`, and reports its level.
    pub(super) fn drain_into(
        &mut self,
        queue: &mut SampleQueue,
        out_channels: usize,
        enabled: bool,
        controls: &RecordingControls,
    ) -> Result<(), String> {
        if self.reader.read_into(&mut self.block) == 0 {
            return Ok(());
        }
        if self.channels == 0 || !self.block.len().is_multiple_of(self.channels) {
            return Err("macOS microphone block is not aligned to whole frames".to_string());
        }
        // Keep the frame count for pacing, but never queue or meter speech
        // from the closed side of an automatic microphone gate.
        if !enabled {
            self.block.fill(0.0);
        }
        self.mapped.clear();
        channel_map::append_mapped(&mut self.mapped, &self.block, self.channels, out_channels);
        let mic_gain = f32::from_bits(controls.mic_gain_amp_bits.load(Ordering::Relaxed));
        emit_mic_meter(controls, &mut self.meter, mic_gain, &self.mapped);
        queue.push_slice(&self.mapped);
        Ok(())
    }
}

pub(super) fn build_mic_stream(
    host: &cpal::Host,
    master_spec: AudioSpec,
    mic_mode: MicMode,
    errors: StreamErrors,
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
    crate::recording::application::DEBUG_LOG.event(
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

    let channels = usize::from(mic_spec.channels);
    let (writer, reader) = capture_ring(
        channels,
        MIC_RING_SECONDS.saturating_mul(mic_spec.sample_rate_hz as usize),
    );
    let stream = build_input_stream_for_format(
        &device,
        &stream_config,
        sample_format,
        writer,
        errors,
        "microphone",
    )?;
    Ok(Some(MicCapture {
        stream,
        reader,
        channels,
        block: Vec::new(),
        mapped: Vec::new(),
        meter: Meter::new(METER_INTERVAL),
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
    writer: CaptureWriter,
    errors: StreamErrors,
    label: &'static str,
) -> Result<cpal::Stream, String> {
    match sample_format {
        cpal::SampleFormat::F32 => {
            build_input_stream_typed::<f32>(device, config, writer, errors, label, "f32")
        }
        cpal::SampleFormat::F64 => {
            build_input_stream_typed::<f64>(device, config, writer, errors, label, "f64")
        }
        cpal::SampleFormat::I8 => {
            build_input_stream_typed::<i8>(device, config, writer, errors, label, "i8")
        }
        cpal::SampleFormat::I16 => {
            build_input_stream_typed::<i16>(device, config, writer, errors, label, "i16")
        }
        cpal::SampleFormat::I24 => {
            build_input_stream_typed::<cpal::I24>(device, config, writer, errors, label, "i24")
        }
        cpal::SampleFormat::I32 => {
            build_input_stream_typed::<i32>(device, config, writer, errors, label, "i32")
        }
        cpal::SampleFormat::I64 => {
            build_input_stream_typed::<i64>(device, config, writer, errors, label, "i64")
        }
        cpal::SampleFormat::U8 => {
            build_input_stream_typed::<u8>(device, config, writer, errors, label, "u8")
        }
        cpal::SampleFormat::U16 => {
            build_input_stream_typed::<u16>(device, config, writer, errors, label, "u16")
        }
        cpal::SampleFormat::U24 => {
            build_input_stream_typed::<cpal::U24>(device, config, writer, errors, label, "u24")
        }
        cpal::SampleFormat::U32 => {
            build_input_stream_typed::<u32>(device, config, writer, errors, label, "u32")
        }
        cpal::SampleFormat::U64 => {
            build_input_stream_typed::<u64>(device, config, writer, errors, label, "u64")
        }
        other => Err(format!(
            "unsupported macOS {label} sample format for recording: {other:?}"
        )),
    }
}

fn build_input_stream_typed<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut writer: CaptureWriter,
    errors: StreamErrors,
    label: &'static str,
    format_label: &'static str,
) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + Copy,
    f32: cpal::FromSample<T>,
{
    let error_callback = move |error| errors.report(error);

    device
        .build_input_stream(
            *config,
            move |data: &[T], _| {
                writer.push(data.len(), data.iter().map(|&v| f32::from_sample(v)));
            },
            error_callback,
            None,
        )
        .map_err(|e| format!("build_input_stream({label}, {format_label}) failed: {e}"))
}

/// What a capture stream reports while it runs: a glitch is counted and the
/// capture goes on, any other error ends it.
#[derive(Clone)]
pub(super) struct StreamErrors {
    pub(super) glitches: Arc<AtomicUsize>,
    pub(super) fatal: SyncSender<cpal::Error>,
}

impl StreamErrors {
    /// Called on CoreAudio's threads, the real-time one included: it neither
    /// allocates nor blocks.
    fn report(&self, error: cpal::Error) {
        if is_glitch(error.kind()) {
            self.glitches.fetch_add(1, Ordering::Relaxed);
        } else {
            let _ = self.fatal.try_send(error);
        }
    }
}

/// The errors after which the stream keeps running, as cpal documents them:
/// `Xrun`, "a buffer underrun or overrun occurred, causing a potential audio
/// glitch" (on macOS cpal raises it for `kAudioDeviceProcessorOverload` and
/// leaves the stream running); `DeviceChanged`, "the stream remains active";
/// `RealtimeDenied`, "audio will still play".
fn is_glitch(kind: cpal::ErrorKind) -> bool {
    matches!(
        kind,
        cpal::ErrorKind::Xrun | cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::RealtimeDenied
    )
}

fn emit_mic_meter(controls: &RecordingControls, meter: &mut Meter, mic_gain: f32, samples: &[f32]) {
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

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn a_glitch_is_counted_and_an_unusable_stream_ends_the_capture() {
        let (fatal, fatal_rx) = mpsc::sync_channel(1);
        let errors = StreamErrors {
            glitches: Arc::new(AtomicUsize::new(0)),
            fatal,
        };

        for kind in [
            cpal::ErrorKind::Xrun,
            cpal::ErrorKind::DeviceChanged,
            cpal::ErrorKind::RealtimeDenied,
        ] {
            errors.report(cpal::Error::new(kind));
        }
        assert_eq!(errors.glitches.load(Ordering::Relaxed), 3);
        assert!(fatal_rx.try_recv().is_err());

        errors.report(cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable));
        assert_eq!(
            fatal_rx.try_recv().map(|error| error.kind()),
            Ok(cpal::ErrorKind::DeviceNotAvailable)
        );
    }
}
