//! Runs the models with transcribe.cpp (ggml): Metal on Apple Silicon,
//! Vulkan on Windows when the build has it, the CPU otherwise. The model
//! stays loaded between chunks and jobs until another one is asked for.
//! The speech detector always computes on the CPU: it is too small to gain
//! from a GPU.

mod log_bridge;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use transcribe_cpp::{
    Backend, CancelToken, Model, ModelOptions, RunOptions, Session, SessionOptions, TimestampKind,
    VadOptions, VadSession, VadSessionOptions,
};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    EngineTranscript, ResolvedModel, TranscriptionEnginePort, TranscriptionEngineRequest,
};
use crate::transcription::domain::Transcript;

/// How often a running chunk checks whether the job was stopped.
const CANCEL_POLL: Duration = Duration::from_millis(20);

pub struct TranscribeCppEngine {
    model: Mutex<Slot<LoadedModel>>,
    detector: Mutex<Slot<VadSession>>,
}

struct LoadedModel {
    device: String,
    session: Session,
}

impl TranscribeCppEngine {
    pub fn new() -> Self {
        Self {
            model: Mutex::new(Slot::empty()),
            detector: Mutex::new(Slot::empty()),
        }
    }
}

impl Default for TranscribeCppEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// What stays loaded from one file, until another file is asked for.
struct Slot<T> {
    loaded: Option<(PathBuf, T)>,
}

impl<T> Slot<T> {
    fn empty() -> Self {
        Self { loaded: None }
    }

    /// What `path` loads, loading it with `load` in place of any other.
    fn get_or_load(
        &mut self,
        path: &Path,
        load: impl FnOnce(&Path) -> AppResult<T>,
    ) -> AppResult<&mut T> {
        if self.loaded.as_ref().is_some_and(|(of, _)| of == path) {
            return Ok(&mut self.loaded.as_mut().expect("checked above").1);
        }
        init_native()?;
        // Frees the previous one before loading the next.
        self.clear();
        let (_, loaded) = self.loaded.insert((path.to_path_buf(), load(path)?));
        Ok(loaded)
    }

    fn clear(&mut self) {
        self.loaded = None;
    }
}

/// The CPU threads the engine computes with: half of the CPUs, at most 4,
/// so that a transcription leaves the rest of the system responsive.
/// whisper.cpp caps its default at 4 too; transcribe.cpp's own default would
/// take every CPU up to 8.
fn cpu_threads() -> i32 {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    i32::try_from((cpus / 2).clamp(1, 4)).unwrap_or(1)
}

/// Routes the native logs and registers the compute backends, once per
/// process and before the first model loads; a build with runtime-loaded
/// backends finds them next to the executable.
fn init_native() -> AppResult<()> {
    static INIT: OnceLock<Result<(), String>> = OnceLock::new();
    INIT.get_or_init(|| {
        log_bridge::route_native_logs();
        transcribe_cpp::init_backends_default().map_err(|e| e.to_string())
    })
    .clone()
    .map_err(|message| AppError::infrastructure("init compute backends", message))
}

/// Loads the model on the GPU when there is one, else on the CPU.
fn load_model(path: &Path) -> AppResult<LoadedModel> {
    let options = ModelOptions {
        backend: Backend::Auto,
        ..ModelOptions::default()
    };
    let model = Model::load_with(path, &options).map_err(|e| native("load model", e))?;
    let session = model
        .session_with(&SessionOptions {
            n_threads: cpu_threads(),
            ..SessionOptions::default()
        })
        .map_err(|e| native("open session", e))?;
    Ok(LoadedModel {
        device: model.backend(),
        session,
    })
}

/// Loads the speech detector, always on the CPU.
fn load_detector(path: &Path) -> AppResult<VadSession> {
    let options = ModelOptions {
        backend: Backend::Cpu,
        ..ModelOptions::default()
    };
    let model = Model::load_with(path, &options).map_err(|e| native("load speech detector", e))?;
    model
        .vad_session_with(&VadSessionOptions {
            n_threads: cpu_threads(),
        })
        .map_err(|e| native("open speech detector session", e))
}

impl TranscriptionEnginePort for TranscribeCppEngine {
    fn load(&self, model: &ResolvedModel) -> AppResult<String> {
        let mut slot = self.model.lock().unwrap();
        let loaded = slot.get_or_load(&model.path, load_model)?;
        Ok(loaded.device.clone())
    }

    /// Speech is any stretch Silero's own defaults call speech: half a
    /// chance or more, for at least a quarter of a second.
    fn has_speech(&self, model: &ResolvedModel, audio_16khz_mono_f32: &[f32]) -> AppResult<bool> {
        if audio_16khz_mono_f32.is_empty() {
            return Ok(false);
        }
        let mut slot = self.detector.lock().unwrap();
        let detector = slot.get_or_load(&model.speech_detector, load_detector)?;
        let heard = detector
            .run(audio_16khz_mono_f32, &VadOptions::default())
            .map_err(|e| native("detect speech", e))?;
        Ok(!heard.segments.is_empty())
    }

    fn transcribe(&self, req: TranscriptionEngineRequest<'_>) -> AppResult<EngineTranscript> {
        if req
            .should_cancel
            .is_some_and(|should_cancel| should_cancel())
        {
            return Err(AppError::cancelled("transcription cancelled"));
        }
        let mut slot = self.model.lock().unwrap();
        let loaded = slot.get_or_load(&req.model.path, load_model)?;
        let run = RunOptions {
            language: Some(req.options.language.clone()),
            timestamps: TimestampKind::None,
            ..RunOptions::default()
        };
        let result = run_cancellable(
            &mut loaded.session,
            req.audio_16khz_mono_f32,
            &run,
            req.should_cancel,
        );
        if result.is_err() && loaded.session.was_aborted() {
            return Err(AppError::cancelled("transcription cancelled"));
        }
        engine_transcript(result)
    }

    fn clear_model_cache(&self) {
        self.model.lock().unwrap().clear();
        self.detector.lock().unwrap().clear();
    }
}

/// Runs the session while a watcher stops it as soon as `should_cancel`
/// says so: a chunk can take seconds on the CPU.
fn run_cancellable(
    session: &mut Session,
    audio: &[f32],
    run: &RunOptions,
    should_cancel: Option<&(dyn Fn() -> bool + Send + Sync)>,
) -> transcribe_cpp::Result<transcribe_cpp::Transcript> {
    let Some(should_cancel) = should_cancel else {
        return session.run(audio, run);
    };
    let token = CancelToken::new();
    session.set_cancel_token(&token);
    let done = AtomicBool::new(false);
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                if should_cancel() {
                    token.cancel();
                    return;
                }
                std::thread::sleep(CANCEL_POLL);
            }
        });
        let result = session.run(audio, run);
        done.store(true, Ordering::Relaxed);
        result
    });
    session.clear_cancel_token();
    result
}

/// What the service gets of a run nobody stopped. A decode that reached the
/// most text the model writes for one call, or was stopped in a loop, is
/// not a failure: the error carries what the model had written.
fn engine_transcript(
    result: transcribe_cpp::Result<transcribe_cpp::Transcript>,
) -> AppResult<EngineTranscript> {
    use transcribe_cpp::Error::{OutputRepetition, OutputTruncated};

    let transcript = |native: &transcribe_cpp::Transcript| Transcript {
        text: native.text.trim().to_string(),
    };
    match result {
        Ok(whole) => Ok(EngineTranscript::Whole(transcript(&whole))),
        Err(
            OutputTruncated {
                partial: Some(written),
                ..
            }
            | OutputRepetition {
                partial: Some(written),
                ..
            },
        ) => Ok(EngineTranscript::CutShort(transcript(&written))),
        Err(e) => Err(native("transcribe chunk", e)),
    }
}

fn native(op: &'static str, error: transcribe_cpp::Error) -> AppError {
    AppError::infrastructure(op, error.to_string())
}

#[cfg(test)]
mod tests {
    use transcribe_cpp::Error;

    use super::engine_transcript;
    use crate::shared::kernel::error::AppError;
    use crate::transcription::application::ports::EngineTranscript;

    fn written(text: &str) -> Option<Box<transcribe_cpp::Transcript>> {
        Some(Box::new(transcribe_cpp::Transcript {
            text: text.into(),
            ..Default::default()
        }))
    }

    #[test]
    fn a_decode_cut_short_gives_what_the_model_had_written() {
        let truncated = Error::OutputTruncated {
            message: "cap".into(),
            partial: written(" Parole dette, "),
        };
        let looping = Error::OutputRepetition {
            message: "loop".into(),
            partial: written("Parole dette"),
        };

        for (error, text) in [(truncated, "Parole dette,"), (looping, "Parole dette")] {
            let got = engine_transcript(Err(error)).unwrap();

            assert!(
                matches!(&got, EngineTranscript::CutShort(partial) if partial.text == text),
                "{got:?}"
            );
        }
    }

    #[test]
    fn any_other_failure_is_the_engine_s() {
        let no_text = Error::OutputTruncated {
            message: "cap".into(),
            partial: None,
        };

        for error in [Error::Backend("device lost".into()), no_text] {
            let got = engine_transcript(Err(error));

            assert!(
                matches!(got, Err(AppError::Infrastructure { .. })),
                "{got:?}"
            );
        }
    }
}
