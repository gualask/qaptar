//! A recording uses one tap and one mixer, with or without an app filter.
mod app;
mod mix;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use crate::recording::application::ports::RecordToWavRequest;
use crate::recording::domain::{LevelMeterSample, LevelMeterSource, MicMode, RecordingControls};
use crate::recording::infrastructure::pipeline::AudioPipeline;
use crate::shared::audio::dsp::Meter;
use crate::shared::audio::{AudioSpec, SampleFormat};

use super::capture_ring::CaptureReader;
use super::core_audio_tap::CoreAudioLoopbackStream;
use super::microphone::{StreamErrors, build_mic_stream};
pub(super) use app::AppCapture;
use mix::Mix;

pub(super) const COMPONENT: &str = "macos_core_audio";
pub(super) const METER_INTERVAL: Duration = Duration::from_millis(100);
const POLL_INTERVAL: Duration = Duration::from_millis(5);

pub(super) fn record_to_wav(
    req: &RecordToWavRequest<'_>,
    app: Option<AppCapture>,
) -> Result<(), String> {
    if req.render_device_id.is_some() {
        crate::recording::application::DEBUG_LOG.event(
            "warn",
            COMPONENT,
            "render_device_ignored",
            &[],
        );
    }
    let (stream, reader) = CoreAudioLoopbackStream::new(app.as_ref().map(AppCapture::objects))?;
    let config = stream.stream_config();
    let spec = AudioSpec::new(config.sample_rate, config.channels, SampleFormat::Float32);
    log_capture_init(spec, app.as_ref());
    let mut capture = Capture::open(stream, reader, app, spec, req.mic_mode)?;
    let mut pipeline = AudioPipeline::create(req.path, spec, req.profile.spec())?;
    let result = capture.record(req, &mut pipeline);
    capture.finish(result, req.path, pipeline)
}

struct Capture {
    stream: CoreAudioLoopbackStream,
    reader: CaptureReader,
    app: Option<AppCapture>,
    mix: Mix,
    fatal: mpsc::Receiver<cpal::Error>,
    glitches: Arc<AtomicUsize>,
    wrote_audio: bool,
}

impl Capture {
    fn open(
        stream: CoreAudioLoopbackStream,
        reader: CaptureReader,
        app: Option<AppCapture>,
        spec: AudioSpec,
        mode: MicMode,
    ) -> Result<Self, String> {
        let (sender, fatal) = mpsc::sync_channel(1);
        let glitches = Arc::new(AtomicUsize::new(0));
        let errors = StreamErrors {
            glitches: glitches.clone(),
            fatal: sender,
        };
        let mic = build_mic_stream(&cpal::default_host(), spec, mode, errors)?;
        Ok(Self {
            stream,
            reader,
            app,
            mix: Mix::new(spec, mic),
            fatal,
            glitches,
            wrote_audio: false,
        })
    }

    fn start(&mut self, controls: &RecordingControls) -> Result<(), String> {
        // Starting the mic while the aggregate's HAL IO is spinning up can
        // deadlock in HALB_IOThread::_WaitForState. Start the microphone first.
        self.mix.play_mic()?;
        self.stream.play()?;
        self.mix.discard_mic_head();
        (controls.on_started)();
        Ok(())
    }

    /// A failed input stops the capture with an error. App exit closes it normally.
    fn poll_inputs(&mut self, mode: MicMode) -> Result<bool, String> {
        if let Ok(error) = self.fatal.try_recv() {
            return Err(format!("macOS microphone stream error: {error}"));
        }
        let Some(app) = &mut self.app else {
            return Ok(true);
        };
        if !app.refresh(&self.stream)? {
            return Ok(false);
        }
        if mode == MicMode::Auto {
            self.mix.set_mic_enabled(app.uses_input());
        }
        Ok(true)
    }

    fn record(
        &mut self,
        req: &RecordToWavRequest<'_>,
        pipeline: &mut AudioPipeline,
    ) -> Result<(), String> {
        let controls = req.controls;
        let mut meter = Meter::new(METER_INTERVAL);
        self.start(controls)?;
        while !controls.stop.load(Ordering::Relaxed) && self.poll_inputs(req.mic_mode)? {
            if !self.mix.next_render_block(&mut self.reader, controls)? {
                std::thread::sleep(POLL_INTERVAL);
                continue;
            }
            self.mix.drain_mic(controls)?;
            let mixed = self.mix.mix(controls);
            emit_output_meter(controls, &mut meter, mixed);
            pipeline.push_interleaved_f32(mixed)?;
            self.wrote_audio |= !mixed.is_empty();
        }
        Ok(())
    }

    fn finish(
        self,
        result: Result<(), String>,
        path: &Path,
        pipeline: AudioPipeline,
    ) -> Result<(), String> {
        let stats = self.stream.stats();
        drop(self.stream);
        log_dropped_samples("system", self.reader.dropped_samples());
        if let Some(mic) = self.mix.mic {
            log_dropped_samples("microphone", mic.reader.dropped_samples());
        }
        log_glitches("microphone", self.glitches.load(Ordering::Relaxed));
        if !self.wrote_audio {
            drop(pipeline);
            let _ = std::fs::remove_file(path);
            result?;
            return Err(format!(
                "macOS tap produced no audio frames (callbacks={}, callback_samples={})",
                stats.callbacks, stats.callback_samples,
            ));
        }
        // On error the writer patches the partial WAV header when dropped.
        result?;
        pipeline.finalize()
    }
}

fn log_capture_init(input_spec: AudioSpec, app: Option<&AppCapture>) {
    let channels_s = input_spec.channels.to_string();
    let sample_rate_s = input_spec.sample_rate_hz.to_string();
    let sources = app.map_or_else(
        || "system".to_string(),
        |app| app.objects().len().to_string(),
    );
    crate::recording::application::DEBUG_LOG.event(
        "info",
        COMPONENT,
        "tap_init",
        &[
            ("channels", channels_s.as_str()),
            ("sample_rate_hz", sample_rate_s.as_str()),
            ("sources", &sources),
        ],
    );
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
