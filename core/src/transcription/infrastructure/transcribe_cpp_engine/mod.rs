//! Runs the models with transcribe.cpp (ggml): Metal on Apple Silicon,
//! Vulkan on Windows when the build has it, the CPU otherwise. The model
//! stays loaded between chunks and jobs until another one is asked for.

mod log_bridge;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use transcribe_cpp::{
    Backend, CancelToken, Model, ModelOptions, RunOptions, Session, SessionOptions, TimestampKind,
};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    ResolvedModel, TranscriptionEnginePort, TranscriptionEngineRequest,
};
use crate::transcription::domain::{ComputeBackend, Segment, Transcript, TranscriptionOptions};

/// How often a running chunk checks whether the job was stopped.
const CANCEL_POLL: Duration = Duration::from_millis(20);

pub struct TranscribeCppEngine {
    loaded: Mutex<Option<Loaded>>,
}

/// What a loaded model depends on: another value loads it again.
#[derive(Debug, Clone, PartialEq)]
struct LoadKey {
    path: PathBuf,
    backend: ComputeBackend,
    cpu_threads: u16,
}

struct Loaded {
    key: LoadKey,
    device: String,
    session: Session,
}

impl TranscribeCppEngine {
    pub fn new() -> Self {
        Self {
            loaded: Mutex::new(None),
        }
    }
}

impl Default for TranscribeCppEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl LoadKey {
    fn new(model: &ResolvedModel, options: &TranscriptionOptions) -> Self {
        Self {
            path: model.path.clone(),
            backend: options.backend,
            cpu_threads: options.cpu_threads,
        }
    }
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

/// The loaded model for `key`, loading it in place of any other.
fn ensure_loaded(slot: &mut Option<Loaded>, key: LoadKey) -> AppResult<&mut Loaded> {
    if slot.as_ref().is_some_and(|loaded| loaded.key == key) {
        return Ok(slot.as_mut().expect("checked above"));
    }
    init_native()?;
    // Frees the previous model before loading the next.
    *slot = None;
    let options = ModelOptions {
        backend: match key.backend {
            ComputeBackend::Auto => Backend::Auto,
            ComputeBackend::CpuOnly => Backend::Cpu,
        },
        ..ModelOptions::default()
    };
    let model = Model::load_with(&key.path, &options).map_err(|e| native("load model", e))?;
    let session = model
        .session_with(&SessionOptions {
            n_threads: i32::from(key.cpu_threads),
            ..SessionOptions::default()
        })
        .map_err(|e| native("open session", e))?;
    Ok(slot.insert(Loaded {
        device: model.backend(),
        key,
        session,
    }))
}

impl TranscriptionEnginePort for TranscribeCppEngine {
    fn load(&self, model: &ResolvedModel, options: &TranscriptionOptions) -> AppResult<String> {
        let mut slot = self.loaded.lock().unwrap();
        let loaded = ensure_loaded(&mut slot, LoadKey::new(model, options))?;
        Ok(loaded.device.clone())
    }

    fn transcribe(&self, req: TranscriptionEngineRequest<'_>) -> AppResult<Transcript> {
        if req
            .should_cancel
            .is_some_and(|should_cancel| should_cancel())
        {
            return Err(AppError::cancelled("transcription cancelled"));
        }
        let mut slot = self.loaded.lock().unwrap();
        let loaded = ensure_loaded(&mut slot, LoadKey::new(req.model, req.options))?;
        let with_words = req.options.model.has_word_timestamps();
        let run = RunOptions {
            language: req.options.language_hint().map(str::to_owned),
            timestamps: if with_words {
                TimestampKind::Word
            } else {
                TimestampKind::None
            },
            ..RunOptions::default()
        };
        let result = run_cancellable(
            &mut loaded.session,
            req.audio_16khz_mono_f32,
            &run,
            req.should_cancel,
        );
        let result = match result {
            Ok(result) => result,
            Err(_) if loaded.session.was_aborted() => {
                return Err(AppError::cancelled("transcription cancelled"));
            }
            Err(e) => return Err(native("transcribe chunk", e)),
        };
        let segments = with_words.then(|| {
            result
                .words
                .iter()
                .map(|word| Segment {
                    t0_s: word.t0_ms as f32 / 1000.0,
                    t1_s: word.t1_ms as f32 / 1000.0,
                    text: word.text.clone(),
                })
                .collect()
        });
        Ok(Transcript {
            text: result.text.trim().to_string(),
            segments,
        })
    }

    fn clear_model_cache(&self) {
        *self.loaded.lock().unwrap() = None;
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

fn native(op: &'static str, error: transcribe_cpp::Error) -> AppError {
    AppError::infrastructure(op, error.to_string())
}
