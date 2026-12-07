use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::DEBUG_LOG;
use crate::transcription::application::ports::TranscriptionPorts;
use crate::transcription::application::types::{
    OnModelProgress, OnTranscriptionChunk, OnTranscriptionEvent, OnTranscriptionFinished,
    OnTranscriptionProgress, OnTranscriptionStarted, TranscriptionState,
};
use crate::transcription::domain::{
    RunError, Transcript, TranscriptionEvent, TranscriptionOptions, TranscriptionRunChunking,
    TranscriptionRunWavRef,
};

use super::chunk_runner::{ProcessUnfinishedChunksArgs, process_unfinished_chunks};
use super::decode::{decode_wav, report_decoded};
use super::models::JobModel;

pub(super) const SAMPLE_RATE_HZ: u32 = 16_000;
const DEFAULT_CHUNK_LEN_S: f32 = 30.0;
const DEFAULT_OVERLAP_S: f32 = 3.0;
const TRANSCRIPTION_DEBUG_COMPONENT: &str = "transcription";

pub(super) struct WorkerCallbacks {
    pub on_started: Option<OnTranscriptionStarted>,
    pub on_progress: Option<OnTranscriptionProgress>,
    pub on_model_download: Option<OnModelProgress>,
    pub on_event: Option<OnTranscriptionEvent>,
    pub on_chunk: Option<OnTranscriptionChunk>,
}

struct RunStartNewArgs<'a> {
    wav_path: PathBuf,
    run_state_path: PathBuf,
    base_options: TranscriptionOptions,
    chunk_len_s: f32,
    overlap_s: f32,
    env: WorkerEnv,
    stop: &'a Arc<AtomicBool>,
    stop_honored: &'a Arc<AtomicBool>,
}

/// What every kind of job works with.
pub(super) struct WorkerEnv {
    pub callbacks: WorkerCallbacks,
    pub ports: TranscriptionPorts,
    pub model: JobModel,
}

pub(super) enum RunWorkerMode {
    StartNew {
        wav_path: PathBuf,
        run_state_path: PathBuf,
        base_options: TranscriptionOptions,
        chunk_len_s: f32,
        overlap_s: f32,
    },
    Resume {
        run_state_path: PathBuf,
    },
}

pub(super) struct FinalizeJobCtx {
    pub job_id: u64,
    pub stop_requested_by_user: Arc<AtomicBool>,
    pub stop_honored: Arc<AtomicBool>,
    pub run_state_path: PathBuf,
    pub wav_path: String,
}

impl WorkerCallbacks {
    /// Also writes the job's events to the diagnostic log, in a session
    /// opened for the WAV once the job knows it.
    fn with_debug_log(self) -> Self {
        let WorkerCallbacks {
            on_started,
            on_progress,
            on_model_download,
            on_event,
            on_chunk,
        } = self;
        Self {
            on_started: Some(Arc::new(move |wav_path: PathBuf| {
                DEBUG_LOG.start_session_for_wav(&wav_path);
                if let Some(cb) = &on_started {
                    cb(wav_path);
                }
            })),
            on_event: Some(Arc::new(move |event: TranscriptionEvent| {
                DEBUG_LOG.event(
                    event.level().as_str(),
                    TRANSCRIPTION_DEBUG_COMPONENT,
                    event.to_string(),
                    &[],
                );
                if let Some(cb) = &on_event {
                    cb(event);
                }
            })),
            on_progress,
            on_model_download,
            on_chunk,
        }
    }
}

pub(super) fn run_worker(
    mode: RunWorkerMode,
    env: WorkerEnv,
    stop: &Arc<AtomicBool>,
    stop_honored: &Arc<AtomicBool>,
) -> AppResult<Transcript> {
    let env = WorkerEnv {
        callbacks: env.callbacks.with_debug_log(),
        ..env
    };
    match mode {
        RunWorkerMode::StartNew {
            wav_path,
            run_state_path,
            base_options,
            chunk_len_s,
            overlap_s,
        } => run_start_new(RunStartNewArgs {
            wav_path,
            run_state_path,
            base_options,
            chunk_len_s,
            overlap_s,
            env,
            stop,
            stop_honored,
        }),
        RunWorkerMode::Resume { run_state_path } => {
            run_resume(run_state_path, env, stop, stop_honored)
        }
    }
}

pub(super) fn finalize_job(
    inner_for_joiner: &Arc<Mutex<crate::transcription::application::service::state::Inner>>,
    ctx: FinalizeJobCtx,
    result: AppResult<Transcript>,
    on_finished: Option<OnTranscriptionFinished>,
) {
    let cancelled = ctx.stop_requested_by_user.load(Ordering::Relaxed)
        && ctx.stop_honored.load(Ordering::Relaxed);
    match &result {
        Ok(_) if cancelled => DEBUG_LOG.end_session_for_wav(
            &ctx.wav_path,
            "info",
            "finished",
            &[("outcome", "cancelled")],
        ),
        Ok(_) => DEBUG_LOG.end_session_for_wav(
            &ctx.wav_path,
            "info",
            "finished",
            &[("outcome", "completed")],
        ),
        Err(error) => DEBUG_LOG.end_session_for_wav(
            &ctx.wav_path,
            "error",
            "finished",
            &[("outcome", "error"), ("error", &error.to_string())],
        ),
    }

    let state_to_emit = {
        let mut inner = inner_for_joiner.lock().unwrap();
        let Some(job) = inner.job.as_ref() else {
            return;
        };
        if job.id != ctx.job_id {
            return;
        }

        inner.job = None;
        inner.state = match result {
            Ok(_) if cancelled => TranscriptionState::Cancelled {
                wav_path: ctx.wav_path.clone(),
            },
            Ok(transcript) => TranscriptionState::Completed {
                wav_path: ctx.wav_path.clone(),
                transcript,
            },
            Err(e) => TranscriptionState::Error {
                wav_path: Some(ctx.wav_path.clone()),
                error: Arc::new(e),
            },
        };
        inner.state.clone()
    };

    if let Some(cb) = on_finished {
        cb(state_to_emit, ctx.run_state_path);
    }
}

fn run_start_new(args: RunStartNewArgs<'_>) -> AppResult<Transcript> {
    let RunStartNewArgs {
        wav_path,
        run_state_path,
        base_options,
        chunk_len_s,
        overlap_s,
        env: WorkerEnv {
            callbacks,
            ports,
            model,
        },
        stop,
        stop_honored,
    } = args;
    if let Some(cb) = callbacks.on_started {
        cb(wav_path.clone());
    }

    if stop.load(Ordering::Relaxed) {
        stop_honored.store(true, Ordering::Relaxed);
        return Ok(Transcript {
            text: String::new(),
            segments: None,
        });
    }

    let audio = decode_wav(&ports, &wav_path, callbacks.on_event.as_ref())?;
    if let Some(cb) = callbacks.on_event.as_ref() {
        report_decoded(cb, &audio);
    }

    let wav_meta = ports.wav_source.fingerprint(&wav_path)?;
    let chunking = chunking_of(chunk_len_s, overlap_s);
    let plan = crate::transcription::domain::compute_chunk_plan(
        audio.len(),
        SAMPLE_RATE_HZ,
        chunking.chunk_len_s,
        chunking.overlap_s,
    )?;
    let mut run_state =
        crate::transcription::domain::new_run_state(wav_meta, chunking, base_options.clone(), plan);
    ports.run_store.save(&run_state_path, &run_state)?;

    process_unfinished_chunks(ProcessUnfinishedChunksArgs {
        audio: &audio,
        run_state: &mut run_state,
        run_state_path: run_state_path.as_path(),
        base_options: &base_options,
        ports: &ports,
        model: &model,
        on_model_download: callbacks.on_model_download.as_ref(),
        on_progress: callbacks.on_progress.as_ref(),
        on_event: callbacks.on_event.as_ref(),
        on_chunk: callbacks.on_chunk.as_ref(),
        stop,
        stop_honored,
    })
}

/// The chunking a run uses: a length or overlap that is not a usable number
/// falls back to the default, and the overlap stays shorter than a chunk.
fn chunking_of(chunk_len_s: f32, overlap_s: f32) -> TranscriptionRunChunking {
    let chunk_len_s = if chunk_len_s.is_finite() && chunk_len_s > 0.0 {
        chunk_len_s
    } else {
        DEFAULT_CHUNK_LEN_S
    };
    let overlap_s = if overlap_s.is_finite() && overlap_s >= 0.0 {
        overlap_s
    } else {
        DEFAULT_OVERLAP_S
    };
    let overlap_s = if overlap_s < chunk_len_s {
        overlap_s
    } else {
        DEFAULT_OVERLAP_S.min((chunk_len_s - 0.1).max(0.0))
    };
    TranscriptionRunChunking {
        sample_rate_hz: SAMPLE_RATE_HZ,
        chunk_len_s,
        overlap_s,
    }
}

fn run_resume(
    run_state_path: PathBuf,
    env: WorkerEnv,
    stop: &Arc<AtomicBool>,
    stop_honored: &Arc<AtomicBool>,
) -> AppResult<Transcript> {
    let WorkerEnv {
        callbacks,
        ports,
        model,
    } = env;
    let mut run_state = ports.run_store.load(&run_state_path)?;
    let wav_path = PathBuf::from(&run_state.wav.path);

    if let Some(cb) = callbacks.on_started {
        cb(wav_path.clone());
    }
    ensure_wav_matches(&ports.wav_source.fingerprint(&wav_path)?, &run_state.wav)?;

    let audio = decode_wav(&ports, &wav_path, callbacks.on_event.as_ref())?;
    let base_options = run_state.base_options.clone();

    process_unfinished_chunks(ProcessUnfinishedChunksArgs {
        audio: &audio,
        run_state: &mut run_state,
        run_state_path: run_state_path.as_path(),
        base_options: &base_options,
        ports: &ports,
        model: &model,
        on_model_download: callbacks.on_model_download.as_ref(),
        on_progress: callbacks.on_progress.as_ref(),
        on_event: callbacks.on_event.as_ref(),
        on_chunk: callbacks.on_chunk.as_ref(),
        stop,
        stop_honored,
    })
}

/// The WAV a checkpoint was made from must not have changed since.
fn ensure_wav_matches(
    current: &TranscriptionRunWavRef,
    recorded: &TranscriptionRunWavRef,
) -> AppResult<()> {
    if current.size_bytes != recorded.size_bytes {
        return Err(AppError::from_rule(RunError::WavChanged("size")));
    }
    if recorded.modified_unix_ms != 0
        && current.modified_unix_ms != 0
        && current.modified_unix_ms != recorded.modified_unix_ms
    {
        return Err(AppError::from_rule(RunError::WavChanged("mtime")));
    }
    Ok(())
}
