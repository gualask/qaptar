use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::recording::domain::{LevelMeterSample, LevelMeterSource, MicMode, RecordingControls};
use crate::recording::infrastructure::pipeline::AudioPipeline;
use crate::shared::audio::dsp::{Meter, SampleQueue, mixer};
use crate::shared::audio::{AudioSpec, SampleFormat};

use super::capture_ring::CaptureReader;
use super::microphone::{MicCapture, StreamErrors, build_mic_stream};

pub(super) const COMPONENT: &str = "macos_core_audio";
/// After this long without system audio, the microphone is written on its own.
const RENDER_SILENCE: Duration = Duration::from_millis(100);
/// How long the loop sleeps when no audio is waiting.
const POLL_INTERVAL: Duration = Duration::from_millis(5);
const MIC_QUEUE_SECONDS: usize = 5;
pub(super) const METER_INTERVAL: Duration = Duration::from_millis(100);

pub fn record_system_mix_to_wav(
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    render_device_id: Option<&str>,
    controls: &RecordingControls,
) -> Result<(), String> {
    if render_device_id.is_some() {
        crate::recording::application::DEBUG_LOG.event(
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

    let (fatal_tx, fatal_rx) = mpsc::sync_channel(1);
    let mic_errors = StreamErrors {
        glitches: Arc::new(AtomicUsize::new(0)),
        fatal: fatal_tx,
    };
    let (mut stream, mut system_reader) = super::core_audio_tap::CoreAudioLoopbackStream::new()?;
    let stream_config = stream.stream_config();
    let input_spec = AudioSpec {
        sample_rate_hz: stream_config.sample_rate,
        channels: stream_config.channels,
        sample_format: SampleFormat::Float32,
    };
    log_system_mix_init(input_spec, sample_format);

    let mic = build_mic_stream(&host, input_spec, mic_mode, mic_errors.clone())?;
    let mut mix = Mix::new(input_spec, mic);
    let mut pipeline = AudioPipeline::create(path, input_spec, out_spec)?;
    let mut output_meter = Meter::new(METER_INTERVAL);
    let mut written_samples = 0usize;

    let capture_result = (|| -> Result<(), String> {
        // Start the microphone before the loopback aggregate: starting the mic
        // AudioUnit while the aggregate's HAL IO is spinning up deadlocks inside
        // HALB_IOThread::_WaitForState (CoreAudio client-framework race).
        mix.play_mic()?;
        stream.play()?;
        // Discard mic audio captured before the loopback delivered anything, so the
        // mic head start doesn't become a constant mix misalignment.
        mix.discard_mic_head();

        while !controls.stop.load(Ordering::Relaxed) {
            if let Ok(err) = fatal_rx.try_recv() {
                return Err(format!("macOS microphone stream error: {err}"));
            }
            if !mix.next_render_block(&mut system_reader, controls)? {
                std::thread::sleep(POLL_INTERVAL);
                continue;
            }
            mix.drain_mic(controls)?;
            let mixed = mix.mix(controls);
            emit_output_meter(controls, &mut output_meter, mixed);
            pipeline.push_interleaved_f32(mixed)?;
            written_samples = written_samples.saturating_add(mixed.len());
        }
        Ok(())
    })();

    let loopback_stats = stream.stats();
    drop(stream);
    log_dropped_samples("system", system_reader.dropped_samples());
    if let Some(mic) = mix.mic {
        log_dropped_samples("microphone", mic.reader.dropped_samples());
    }
    log_glitches("microphone", mic_errors.glitches.load(Ordering::Relaxed));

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

fn log_system_mix_init(input_spec: AudioSpec, sample_format: cpal::SampleFormat) {
    let channels_s = input_spec.channels.to_string();
    let sample_rate_s = input_spec.sample_rate_hz.to_string();
    let sample_format_s = format!("{sample_format:?}");
    crate::recording::application::DEBUG_LOG.event(
        "info",
        COMPONENT,
        "system_mix_init",
        &[
            ("channels", channels_s.as_str()),
            ("sample_rate_hz", sample_rate_s.as_str()),
            ("cpal_sample_format", sample_format_s.as_str()),
        ],
    );
}

/// What the mix carries from one block to the next: the system audio block
/// being written, the microphone and its queue, and the gate between them.
struct Mix {
    channels: usize,
    mic: Option<MicCapture>,
    mic_queue: SampleQueue,
    mic_tmp: Vec<f32>,
    last_mic_frame: Vec<f32>,
    mic_gate_gain: f32,
    mic_gate_step_per_frame: f32,
    render_block: Vec<f32>,
    mixed: Vec<f32>,
    last_render: Instant,
}

impl Mix {
    fn new(spec: AudioSpec, mic: Option<MicCapture>) -> Self {
        let channels = usize::from(spec.channels);
        let max_mic_samples = MIC_QUEUE_SECONDS
            .saturating_mul(spec.sample_rate_hz as usize)
            .saturating_mul(channels);
        Self {
            channels,
            mic,
            mic_queue: SampleQueue::new(max_mic_samples),
            mic_tmp: Vec::new(),
            last_mic_frame: vec![0.0; channels],
            mic_gate_gain: 0.0,
            mic_gate_step_per_frame: 1.0 / ((spec.sample_rate_hz as f32 * 8.0) / 1000.0).max(1.0),
            render_block: Vec::new(),
            mixed: Vec::new(),
            last_render: Instant::now(),
        }
    }

    fn play_mic(&self) -> Result<(), String> {
        let Some(mic) = self.mic.as_ref() else {
            return Ok(());
        };
        mic.stream
            .play()
            .map_err(|e| format!("macOS microphone stream play failed: {e}"))
    }

    /// Called once both streams play: drops the microphone audio captured so
    /// far and counts the render silence from now.
    fn discard_mic_head(&mut self) {
        if let Some(mic) = self.mic.as_mut() {
            mic.reader.clear();
        }
        self.last_render = Instant::now();
    }

    /// Reads the next block of system audio. The tap goes quiet when no
    /// process is rendering audio, so a mic-only session would otherwise
    /// never write anything: after `RENDER_SILENCE` the block is silence sized
    /// to the queued mic audio, and the mic capture rate paces the writes.
    /// `false` when there is nothing to write yet.
    fn next_render_block(
        &mut self,
        system: &mut CaptureReader,
        controls: &RecordingControls,
    ) -> Result<bool, String> {
        if system.read_into(&mut self.render_block) == 0 {
            self.drain_mic(controls)?;
            let mic_samples = self.mic_queue.available() / self.channels * self.channels;
            if self.mic.is_none() || mic_samples == 0 || self.last_render.elapsed() < RENDER_SILENCE
            {
                return Ok(false);
            }
            self.render_block.resize(mic_samples, 0.0);
        }
        self.last_render = Instant::now();
        Ok(true)
    }

    fn drain_mic(&mut self, controls: &RecordingControls) -> Result<(), String> {
        match self.mic.as_mut() {
            Some(mic) => mic.drain_into(&mut self.mic_queue, self.channels, controls),
            None => Ok(()),
        }
    }

    /// The render block mixed with the queued microphone audio.
    fn mix(&mut self, controls: &RecordingControls) -> &[f32] {
        let render_gain = f32::from_bits(controls.render_gain_amp_bits.load(Ordering::Relaxed));
        let mic_gain = f32::from_bits(controls.mic_gain_amp_bits.load(Ordering::Relaxed));
        self.mixed.clear();
        self.mixed.resize(self.render_block.len(), 0.0);
        mixer::mix_into(
            &mut self.mixed,
            &self.render_block,
            mixer::MixMicState {
                mic_queue: &mut self.mic_queue,
                mic_tmp: &mut self.mic_tmp,
                last_mic_frame: &mut self.last_mic_frame,
                gains: mixer::Gains {
                    render: render_gain,
                    mic: mic_gain,
                },
                mic_enabled: self.mic.is_some(),
                channels: self.channels,
                mic_gate_gain: &mut self.mic_gate_gain,
                mic_gate_step_per_frame: self.mic_gate_step_per_frame,
            },
        );
        &self.mixed
    }
}

/// The glitches a stream reported, which may have left short gaps.
fn log_glitches(source: &str, glitches: usize) {
    if glitches == 0 {
        return;
    }
    let glitches = glitches.to_string();
    crate::recording::application::DEBUG_LOG.event(
        "warn",
        COMPONENT,
        "capture_stream_glitches",
        &[("source", source), ("count", glitches.as_str())],
    );
}

/// Audio lost because the recording thread fell behind the capture.
fn log_dropped_samples(source: &str, dropped: usize) {
    if dropped == 0 {
        return;
    }
    let dropped = dropped.to_string();
    crate::recording::application::DEBUG_LOG.event(
        "warn",
        COMPONENT,
        "capture_samples_dropped",
        &[("source", source), ("samples", dropped.as_str())],
    );
}

fn emit_output_meter(controls: &RecordingControls, meter: &mut Meter, samples: &[f32]) {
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
