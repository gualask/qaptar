use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::DEBUG_LOG;
use crate::transcription::application::ports::{
    TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionPorts,
};
use crate::transcription::application::types::{
    OnModelProgress, OnTranscriptionChunk, OnTranscriptionEvent, OnTranscriptionFinished,
    OnTranscriptionProgress, OnTranscriptionStarted, TranscriptionState,
};
use crate::transcription::domain::{
    ChunkStatus, Transcript, TranscriptionOptions, TranscriptionRunChunking, TranscriptionRunState,
    TranscriptionRunWavRef,
};
use crate::transcription::domain::{
    EngineWarning, RunError, TranscriptionEvent, catalog_model, final_text_if_complete,
    merge_chunks,
};

use super::TranscriptionService;
use super::models::JobModel;

const SAMPLE_RATE_HZ: u32 = 16_000;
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
        start_from_chunk: Option<u32>,
    },
    RedoOne {
        run_state_path: PathBuf,
        chunk_index: u32,
    },
}

pub(super) struct FinalizeJobCtx {
    pub job_id: u64,
    pub stop_requested_by_user: Arc<AtomicBool>,
    pub stop_honored: Arc<AtomicBool>,
    pub run_state_path: PathBuf,
    pub wav_path: String,
}

struct ProcessPendingChunksArgs<'a> {
    audio: &'a [f32],
    run_state: &'a mut TranscriptionRunState,
    run_state_path: &'a Path,
    base_options: &'a TranscriptionOptions,
    start_from_chunk: Option<u32>,
    ports: &'a TranscriptionPorts,
    model: &'a JobModel,
    on_model_download: Option<&'a OnModelProgress>,
    on_progress: Option<&'a OnTranscriptionProgress>,
    on_event: Option<&'a OnTranscriptionEvent>,
    on_chunk: Option<&'a OnTranscriptionChunk>,
    stop: &'a Arc<AtomicBool>,
    stop_honored: &'a Arc<AtomicBool>,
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
        RunWorkerMode::Resume {
            run_state_path,
            start_from_chunk,
        } => run_resume(run_state_path, start_from_chunk, env, stop, stop_honored),
        RunWorkerMode::RedoOne {
            run_state_path,
            chunk_index,
        } => run_redo_one(run_state_path, chunk_index, env, stop, stop_honored),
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

    if let Some(cb) = callbacks.on_event.as_ref() {
        cb(TranscriptionEvent::DecodingWav {
            wav_path: wav_path.clone(),
        });
    }
    let audio = crate::transcription::application::wav_decode::load_wav_as_mono_16khz_f32(
        ports.wav_source.as_ref(),
        &wav_path,
    )?;
    if let Some(cb) = callbacks.on_event.as_ref() {
        cb(TranscriptionEvent::WavDecoded {
            duration_s: audio.len() as f32 / SAMPLE_RATE_HZ as f32,
        });
        if crate::shared::kernel::diagnostic::debug_log::is_enabled() {
            let stats = compute_audio_stats(&audio);
            cb(TranscriptionEvent::AudioStats {
                peak_abs: stats.peak_abs,
                rms: stats.rms,
                mean: stats.mean,
            });
        }
    }

    let wav_meta = ports.wav_source.fingerprint(&wav_path)?;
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
    let chunking = TranscriptionRunChunking {
        sample_rate_hz: SAMPLE_RATE_HZ,
        chunk_len_s,
        overlap_s,
    };
    let plan = crate::transcription::domain::compute_chunk_plan(
        audio.len(),
        SAMPLE_RATE_HZ,
        chunk_len_s,
        overlap_s,
    )?;
    let mut run_state =
        crate::transcription::domain::new_run_state(wav_meta, chunking, base_options.clone(), plan);
    ports.run_store.save(&run_state_path, &run_state)?;

    process_pending_chunks(ProcessPendingChunksArgs {
        audio: &audio,
        run_state: &mut run_state,
        run_state_path: run_state_path.as_path(),
        base_options: &base_options,
        start_from_chunk: None,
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

#[derive(Debug, Clone, Copy)]
struct AudioStats {
    peak_abs: f32,
    rms: f32,
    mean: f32,
}

fn compute_audio_stats(audio: &[f32]) -> AudioStats {
    if audio.is_empty() {
        return AudioStats {
            peak_abs: 0.0,
            rms: 0.0,
            mean: 0.0,
        };
    }

    let mut peak_abs = 0.0f32;
    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    for &x in audio {
        let ax = x.abs();
        if ax > peak_abs {
            peak_abs = ax;
        }
        sum += x as f64;
        sum_sq += (x as f64) * (x as f64);
    }
    let n = audio.len() as f64;
    let mean = (sum / n) as f32;
    let rms = (sum_sq / n).sqrt() as f32;
    AudioStats {
        peak_abs,
        rms,
        mean,
    }
}

fn run_resume(
    run_state_path: PathBuf,
    start_from_chunk: Option<u32>,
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

    if let Some(cb) = callbacks.on_event.as_ref() {
        cb(TranscriptionEvent::DecodingWav {
            wav_path: wav_path.clone(),
        });
    }
    let audio = crate::transcription::application::wav_decode::load_wav_as_mono_16khz_f32(
        ports.wav_source.as_ref(),
        &wav_path,
    )?;
    let base_options = run_state.base_options.clone();

    process_pending_chunks(ProcessPendingChunksArgs {
        audio: &audio,
        run_state: &mut run_state,
        run_state_path: run_state_path.as_path(),
        base_options: &base_options,
        start_from_chunk,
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

fn run_redo_one(
    run_state_path: PathBuf,
    chunk_index: u32,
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

    if let Some(cb) = callbacks.on_event.as_ref() {
        cb(TranscriptionEvent::DecodingWav {
            wav_path: wav_path.clone(),
        });
    }
    let audio = crate::transcription::application::wav_decode::load_wav_as_mono_16khz_f32(
        ports.wav_source.as_ref(),
        &wav_path,
    )?;
    let base_options = run_state.base_options.clone();

    let Some(chunk) = run_state.chunks.iter_mut().find(|c| c.index == chunk_index) else {
        return Err(AppError::from_rule(RunError::ChunkNotFound(chunk_index)));
    };
    chunk.status = ChunkStatus::Pending;
    chunk.error = None;
    chunk.result = None;
    chunk.options_used = base_options.clone();
    ports.run_store.save(&run_state_path, &run_state)?;

    process_pending_chunks(ProcessPendingChunksArgs {
        audio: &audio,
        run_state: &mut run_state,
        run_state_path: run_state_path.as_path(),
        base_options: &base_options,
        start_from_chunk: Some(chunk_index),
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

fn process_pending_chunks(args: ProcessPendingChunksArgs<'_>) -> AppResult<Transcript> {
    if let Some(cb) = args.on_event {
        cb(TranscriptionEvent::ResolvingModel);
    }

    let base_options = args.base_options;

    let should_cancel = || args.stop.load(Ordering::Relaxed);
    let resolved_model = match args.model.library.resolve(
        base_options.model,
        args.model.allow_download,
        args.on_model_download,
        &should_cancel,
    ) {
        Err(AppError::Cancelled { .. }) => {
            // Stopped while downloading: the run stays as it was.
            args.stop_honored.store(true, Ordering::Relaxed);
            return Ok(merge_chunks(args.run_state));
        }
        resolved => resolved?,
    };

    let device = args.ports.engine.load(&resolved_model, base_options)?;
    if let Some(cb) = args.on_event {
        let entry = catalog_model(resolved_model.model);
        cb(TranscriptionEvent::ModelReady {
            repo_id: entry.repo_id.to_string(),
            revision: entry.commit.to_string(),
            device,
        });
    }

    let total_chunks = u32::try_from(args.run_state.chunks.len()).unwrap_or(u32::MAX);

    for i in 0..args.run_state.chunks.len() {
        if args.stop.load(Ordering::Relaxed) {
            args.stop_honored.store(true, Ordering::Relaxed);
            if let Some(cb) = args.on_event {
                cb(TranscriptionEvent::Cancelling);
            }
            break;
        }

        let (start_sample, len_samples) = {
            let chunk = &args.run_state.chunks[i];
            if chunk.status != ChunkStatus::Pending {
                continue;
            }
            if let Some(start) = args.start_from_chunk
                && chunk.index < start
            {
                continue;
            }
            (chunk.start_sample, chunk.len_samples)
        };

        let start = usize::try_from(start_sample).unwrap_or(0);
        let end = start
            .saturating_add(len_samples as usize)
            .min(args.audio.len());
        let chunk_audio = &args.audio[start..end];

        if let Some(cb) = args.on_event {
            cb(TranscriptionEvent::TranscribingChunk {
                number: (i as u32).saturating_add(1),
                total: total_chunks,
            });
        }

        let should_cancel = || args.stop.load(Ordering::Relaxed);
        let transcribed = transcribe_chunk(
            args.ports.engine.as_ref(),
            TranscriptionEngineRequest {
                audio_16khz_mono_f32: chunk_audio,
                model: &resolved_model,
                options: base_options,
                should_cancel: Some(&should_cancel),
            },
        );

        let mut error_to_return: Option<AppError> = None;
        let mut failed_chunk: Option<(u32, ChunkStatus)> = None;
        {
            let chunk = &mut args.run_state.chunks[i];
            chunk.options_used = base_options.clone();
            match transcribed {
                Ok((transcript, warning)) => {
                    if let (Some(cb), Some(warning)) = (args.on_event, warning) {
                        cb(TranscriptionEvent::EngineWarning(warning));
                    }
                    chunk.status = ChunkStatus::Done;
                    chunk.result = Some(transcript.into());
                    chunk.error = None;
                }
                Err(AppError::Cancelled { .. }) => {
                    args.stop_honored.store(true, Ordering::Relaxed);
                    break;
                }
                Err(e) => {
                    chunk.status = ChunkStatus::Error;
                    let msg = e.to_string();
                    if let Some(cb) = args.on_event {
                        cb(TranscriptionEvent::ChunkFailed {
                            number: (i as u32).saturating_add(1),
                            total: total_chunks,
                            error: msg.clone(),
                        });
                    }
                    chunk.error = Some(msg);
                    chunk.result = None;
                    failed_chunk = Some((chunk.index, chunk.status));
                    error_to_return = Some(e);
                }
            }
        }

        if let Some(e) = error_to_return {
            args.ports
                .run_store
                .save(args.run_state_path, args.run_state)?;
            if let (Some(cb), Some((idx, status))) = (args.on_chunk, failed_chunk) {
                cb(idx, status, String::new());
            }
            return Err(e);
        }

        args.ports
            .run_store
            .save(args.run_state_path, args.run_state)?;

        if let Some(cb) = args.on_chunk {
            let chunk = &args.run_state.chunks[i];
            let text = chunk
                .result
                .as_ref()
                .map(|r| r.text.clone())
                .unwrap_or_default();
            cb(chunk.index, chunk.status, text);
        }

        let done_chunks = args
            .run_state
            .chunks
            .iter()
            .filter(|c| c.status == ChunkStatus::Done)
            .count() as u32;
        if let Some(cb) = args.on_progress {
            cb(TranscriptionService::progress_for(
                done_chunks,
                total_chunks,
            ));
        }
    }

    let final_txt_path = args.run_state_path.with_extension("final.txt");
    if let Some(cb) = args.on_event {
        cb(TranscriptionEvent::FinalizingTranscript);
    }
    if let Some(text) = final_text_if_complete(args.run_state) {
        args.ports
            .run_store
            .write_final_text(&final_txt_path, &text)?;
    }

    Ok(merge_chunks(args.run_state))
}

/// Transcribes a chunk, keeping only what the run's filters let through:
/// a chunk too quiet to hold speech never reaches the model, and a transcript
/// of punctuation alone is dropped. Whatever is kept may come with a warning.
fn transcribe_chunk(
    engine: &dyn TranscriptionEnginePort,
    req: TranscriptionEngineRequest<'_>,
) -> AppResult<(Transcript, Option<EngineWarning>)> {
    let options = req.options;
    let audio = req.audio_16khz_mono_f32;
    let empty = || Transcript {
        text: String::new(),
        segments: options.model.has_word_timestamps().then_some(Vec::new()),
    };
    if options.filters.skips(audio) {
        return Ok((empty(), None));
    }
    let transcript = engine.transcribe(req)?;
    let audio_s = audio.len() as f32 / SAMPLE_RATE_HZ as f32;
    if options.filters.drops(&transcript.text, audio_s) {
        return Ok((empty(), None));
    }
    let warning = EngineWarning::for_transcript(&transcript.text, audio_s);
    Ok((transcript, warning))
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::transcribe_chunk;
    use crate::shared::kernel::error::AppResult;
    use crate::transcription::application::ports::{
        ResolvedModel, TranscriptionEnginePort, TranscriptionEngineRequest,
    };
    use crate::transcription::domain::{Transcript, TranscriptionModel, TranscriptionOptions};

    /// An engine that answers every chunk with the same text.
    struct Answer {
        text: &'static str,
        calls: AtomicUsize,
    }

    impl TranscriptionEnginePort for Answer {
        fn load(
            &self,
            _model: &ResolvedModel,
            _options: &TranscriptionOptions,
        ) -> AppResult<String> {
            Ok("test".into())
        }

        fn transcribe(&self, _req: TranscriptionEngineRequest<'_>) -> AppResult<Transcript> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            Ok(Transcript {
                text: self.text.into(),
                segments: None,
            })
        }
    }

    /// The text kept, whether it came with a warning, and the engine's calls.
    fn run_chunk(
        text: &'static str,
        options: &TranscriptionOptions,
        audio: &[f32],
    ) -> (String, bool, usize) {
        let engine = Answer {
            text,
            calls: AtomicUsize::new(0),
        };
        let model = ResolvedModel {
            model: TranscriptionModel::Parakeet,
            path: "model.gguf".into(),
        };
        let (transcript, warning) = transcribe_chunk(
            &engine,
            TranscriptionEngineRequest {
                audio_16khz_mono_f32: audio,
                model: &model,
                options,
                should_cancel: None,
            },
        )
        .unwrap();
        (
            transcript.text,
            warning.is_some(),
            engine.calls.load(Ordering::Relaxed),
        )
    }

    fn opts() -> TranscriptionOptions {
        TranscriptionOptions {
            model: TranscriptionModel::Parakeet,
            ..TranscriptionOptions::default()
        }
    }

    #[test]
    fn a_quiet_chunk_never_reaches_the_model() {
        let mut options = opts();
        options.filters.skip_low_level.enabled = true;

        assert_eq!(
            run_chunk("Sì.", &options, &[0.0; 16_000]),
            (String::new(), false, 0)
        );
        assert_eq!(
            run_chunk("Sì.", &options, &[0.5; 16_000]),
            ("Sì.".into(), false, 1)
        );
    }

    #[test]
    fn a_punctuation_only_transcript_is_dropped_without_a_warning() {
        let options = opts();
        let long = [0.5; 3 * 16_000];

        assert_eq!(run_chunk(" . ", &options, &long), (String::new(), false, 1));
        assert_eq!(
            run_chunk(" . ", &options, &long[..16_000]),
            (" . ".into(), false, 1)
        );
    }

    #[test]
    fn an_empty_transcript_of_long_audio_is_kept_with_a_warning() {
        let long = [0.5; 3 * 16_000];

        assert_eq!(run_chunk("", &opts(), &long), (String::new(), true, 1));
    }
}
