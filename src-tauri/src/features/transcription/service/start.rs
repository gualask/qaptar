use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::path::{Path, PathBuf};

use crate::features::transcription::ports::TranscriptionEngineRequest;
use crate::features::transcription::domain::Transcript;
use crate::features::transcription::domain::{ChunkStatus, TranscriptionRunChunking, TranscriptionRunWavRef};
use crate::features::transcription::state::TranscriptionJob;
use crate::features::transcription::types::{
    RedoChunkTranscriptionRequest, ResumeTranscriptionRequest, StartTranscriptionRequest,
    TranscriptionState,
};
use crate::shared::error::{AppError, AppResult};
use crate::shared::logging::LogLevel;

use super::TranscriptionService;

const SAMPLE_RATE_HZ: u32 = 16_000;
const CHUNK_LEN_S: f32 = 30.0;
const OVERLAP_S: f32 = 3.0;

struct FinalizeJobCtx {
    job_id: u64,
    stop_requested_by_user: Arc<std::sync::atomic::AtomicBool>,
    stop_honored: Arc<std::sync::atomic::AtomicBool>,
    run_state_path: PathBuf,
    wav_path: String,
}

impl TranscriptionService {
    pub fn start(&self, req: StartTranscriptionRequest) -> AppResult<()> {
        let job_id = self.ensure_idle()?;

        if !req.wav_path.is_file() {
            return Err(AppError::invalid_input(format!(
                "wav_path is not a file: {}",
                req.wav_path.display()
            )));
        }
        if req.run_state_path.is_file() {
            return Err(AppError::invalid_input(
                "a transcription run already exists for this WAV + options (use resume/redo)",
            ));
        }

        let (stop, stop_requested_by_user) = (
            Arc::new(std::sync::atomic::AtomicBool::new(false)),
            Arc::new(std::sync::atomic::AtomicBool::new(false)),
        );
        let stop_honored = Arc::new(std::sync::atomic::AtomicBool::new(false));

        {
            let mut inner = self.inner.lock().unwrap();
            inner.state = TranscriptionState::Running {
                wav_path: req.wav_path.display().to_string(),
                progress: Self::initial_progress(1),
                cancel_requested: false,
            };
            inner.job = Some(TranscriptionJob {
                id: job_id,
                stop: Arc::clone(&stop),
                stop_requested_by_user: Arc::clone(&stop_requested_by_user),
                joiner: None,
            });
        }

        let wav_path_in_thread = req.wav_path.clone();
        let run_state_path_in_thread = req.run_state_path.clone();
        let stop_honored_in_thread = Arc::clone(&stop_honored);
        let base_options_in_thread =
            serde_json::to_value(&req.options).map_err(|e| AppError::invalid_input(e.to_string()))?;
        let on_started_in_thread = req.on_started.clone();
        let on_progress_in_thread = req.on_progress.clone();
        let on_model_download_in_thread = req.on_model_download.clone();
        let on_log_in_thread = req.on_log.clone();
        let on_chunk_in_thread = req.on_chunk.clone();
        let model_resolver_in_thread = std::sync::Arc::clone(&self.ports.model_resolver);
        let engine_in_thread = std::sync::Arc::clone(&self.ports.engine);

        let worker = thread::spawn(move || {
            if let Some(cb) = on_started_in_thread {
                cb(wav_path_in_thread.clone());
            }

            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                stop_honored_in_thread.store(true, Ordering::Relaxed);
                return Ok(Transcript {
                    text: String::new(),
                    segments: None,
                });
            }

            if let Some(cb) = on_log_in_thread.as_ref() {
                cb(
                    LogLevel::Info,
                    "Decoding WAV…".to_string(),
                    Some(wav_path_in_thread.display().to_string()),
                );
            }

            // v0: decode the WAV (mono 16k f32) and call into the engine once.
            let audio =
                crate::features::transcription::usecases::load_wav_as_mono_16khz_f32(&wav_path_in_thread)?;
            if let Some(cb) = on_log_in_thread.as_ref() {
                cb(
                    LogLevel::Info,
                    format!("WAV decoded ({:.1}s)", audio.len() as f32 / SAMPLE_RATE_HZ as f32),
                    None,
                );
            }
            let wav_meta = wav_ref_for_path(&wav_path_in_thread)?;
            let chunking = TranscriptionRunChunking {
                sample_rate_hz: SAMPLE_RATE_HZ,
                chunk_len_s: CHUNK_LEN_S,
                overlap_s: OVERLAP_S,
            };
            let plan = crate::features::transcription::usecases::compute_chunk_plan(
                audio.len(),
                SAMPLE_RATE_HZ,
                CHUNK_LEN_S,
                OVERLAP_S,
            )?;
            let mut run_state = crate::features::transcription::usecases::new_run_state(
                &wav_path_in_thread,
                wav_meta,
                chunking,
                base_options_in_thread.clone(),
                plan,
            );
            crate::features::transcription::usecases::save_run_state_atomic(
                &run_state_path_in_thread,
                &run_state,
            )?;

            process_pending_chunks(ProcessPendingChunksArgs {
                audio: &audio,
                run_state: &mut run_state,
                run_state_path: run_state_path_in_thread.as_path(),
                base_options: &base_options_in_thread,
                resume_overrides: serde_json::Value::Null,
                start_from_chunk: None,
                model_resolver: &model_resolver_in_thread,
                engine: &engine_in_thread,
                on_model_download: on_model_download_in_thread.as_ref(),
                on_progress: on_progress_in_thread.as_ref(),
                on_log: on_log_in_thread.as_ref(),
                on_chunk: on_chunk_in_thread.as_ref(),
                stop: &stop,
                stop_honored: &stop_honored_in_thread,
            })
        });

        let inner_for_joiner = Arc::clone(&self.inner);
        let wav_path_for_joiner = req.wav_path.clone();
        let run_state_path_for_joiner = req.run_state_path.clone();
        let stop_honored_for_joiner = Arc::clone(&stop_honored);
        let on_finished_for_joiner = req.on_finished;

        let joiner = thread::spawn(move || {
            let result: AppResult<Transcript> = match worker.join() {
                Ok(r) => r,
                Err(panic) => {
                    let msg = crate::shared::panic::panic_payload_to_string(&*panic);
                    if crate::shared::diagnostic::debug_log::is_enabled() {
                        crate::shared::diagnostic::debug_log::event(
                            "error",
                            "panic",
                            "transcription thread",
                            &[("message", msg.as_str())],
                        );
                    }
                    Err(AppError::infrastructure(
                        "transcription thread",
                        format!("panicked: {msg}"),
                    ))
                }
            };

            let (state_to_emit, cancelled) = {
                let mut inner = inner_for_joiner.lock().unwrap();
                let Some(job) = inner.job.as_ref() else {
                    return;
                };
                if job.id != job_id {
                    return;
                }

                inner.job = None;
                let wav_path_str = wav_path_for_joiner.display().to_string();
                let cancelled = stop_requested_by_user.load(Ordering::Relaxed)
                    && stop_honored_for_joiner.load(Ordering::Relaxed);
                inner.state = match result {
                    Ok(_) if cancelled => TranscriptionState::Cancelled {
                        wav_path: wav_path_str,
                    },
                    Ok(transcript) => TranscriptionState::Completed {
                        wav_path: wav_path_str,
                        transcript,
                    },
                    Err(e) => TranscriptionState::Error {
                        wav_path: Some(wav_path_str),
                        message: e.to_string(),
                    },
                };
                (inner.state.clone(), cancelled)
            };

            if let Some(cb) = on_finished_for_joiner {
                cb(
                    state_to_emit,
                    if cancelled {
                        Some(run_state_path_for_joiner)
                    } else {
                        None
                    },
                );
            }
        });

        self.inner
            .lock()
            .unwrap()
            .job
            .as_mut()
            .expect("set above")
            .joiner = Some(joiner);

        Ok(())
    }

    pub fn resume(&self, req: ResumeTranscriptionRequest) -> AppResult<()> {
        crate::features::transcription::usecases::validate_override_patch(&req.overrides)?;
        let job_id = self.ensure_idle()?;

        let wav_path_for_state = {
            let run_state =
                crate::features::transcription::usecases::load_run_state(&req.run_state_path)?;
            run_state.wav.path
        };

        let (stop, stop_requested_by_user) = {
            let mut inner = self.inner.lock().unwrap();
            inner.state = TranscriptionState::Running {
                wav_path: wav_path_for_state,
                progress: Self::initial_progress(1),
                cancel_requested: false,
            };
            inner.job = Some(TranscriptionJob {
                id: job_id,
                stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                stop_requested_by_user: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                joiner: None,
            });
            let job = inner.job.as_ref().unwrap();
            (Arc::clone(&job.stop), Arc::clone(&job.stop_requested_by_user))
        };

        let run_state_path_in_thread = req.run_state_path.clone();
        let overrides_in_thread = req.overrides.clone();
        let start_from_chunk = req.start_from_chunk;
        let stop_honored_in_thread = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_honored_for_joiner = Arc::clone(&stop_honored_in_thread);
        let wav_path_for_joiner = {
            let run_state =
                crate::features::transcription::usecases::load_run_state(&req.run_state_path)?;
            run_state.wav.path
        };
        let on_started_in_thread = req.on_started.clone();
        let on_progress_in_thread = req.on_progress.clone();
        let on_model_download_in_thread = req.on_model_download.clone();
        let on_log_in_thread = req.on_log.clone();
        let on_chunk_in_thread = req.on_chunk.clone();
        let model_resolver_in_thread = std::sync::Arc::clone(&self.ports.model_resolver);
        let engine_in_thread = std::sync::Arc::clone(&self.ports.engine);

        let worker = thread::spawn(move || {
            let mut run_state =
                crate::features::transcription::usecases::load_run_state(&run_state_path_in_thread)?;
            let wav_path = PathBuf::from(&run_state.wav.path);
            if let Some(cb) = on_started_in_thread {
                cb(wav_path.clone());
            }
            ensure_wav_matches(&wav_path, &run_state.wav)?;
            if let Some(cb) = on_log_in_thread.as_ref() {
                cb(LogLevel::Info, "Decoding WAV…".to_string(), Some(wav_path.display().to_string()));
            }
            let audio =
                crate::features::transcription::usecases::load_wav_as_mono_16khz_f32(&wav_path)?;
            let base_options = run_state.base_options.clone();

            process_pending_chunks(ProcessPendingChunksArgs {
                audio: &audio,
                run_state: &mut run_state,
                run_state_path: run_state_path_in_thread.as_path(),
                base_options: &base_options,
                resume_overrides: overrides_in_thread,
                start_from_chunk,
                model_resolver: &model_resolver_in_thread,
                engine: &engine_in_thread,
                on_model_download: on_model_download_in_thread.as_ref(),
                on_progress: on_progress_in_thread.as_ref(),
                on_log: on_log_in_thread.as_ref(),
                on_chunk: on_chunk_in_thread.as_ref(),
                stop: &stop,
                stop_honored: &stop_honored_in_thread,
            })
        });

        let inner_for_joiner = Arc::clone(&self.inner);
        let run_state_path_for_joiner = req.run_state_path.clone();
        let on_finished_for_joiner = req.on_finished;

        let joiner = thread::spawn(move || {
            let result: AppResult<Transcript> = match worker.join() {
                Ok(r) => r,
                Err(_) => Err(AppError::infrastructure("transcription thread", "panicked".to_string())),
            };
            finalize_job(
                &inner_for_joiner,
                FinalizeJobCtx {
                    job_id,
                    stop_requested_by_user,
                    stop_honored: stop_honored_for_joiner,
                    run_state_path: run_state_path_for_joiner,
                    wav_path: wav_path_for_joiner,
                },
                result,
                on_finished_for_joiner,
            )
        });

        self.inner.lock().unwrap().job.as_mut().unwrap().joiner = Some(joiner);
        Ok(())
    }

    pub fn redo_chunk(&self, req: RedoChunkTranscriptionRequest) -> AppResult<()> {
        crate::features::transcription::usecases::validate_override_patch(&req.overrides)?;
        let job_id = self.ensure_idle()?;

        let wav_path_for_state = {
            let run_state =
                crate::features::transcription::usecases::load_run_state(&req.run_state_path)?;
            run_state.wav.path
        };

        let (stop, stop_requested_by_user) = {
            let mut inner = self.inner.lock().unwrap();
            inner.state = TranscriptionState::Running {
                wav_path: wav_path_for_state,
                progress: Self::initial_progress(1),
                cancel_requested: false,
            };
            inner.job = Some(TranscriptionJob {
                id: job_id,
                stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                stop_requested_by_user: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                joiner: None,
            });
            let job = inner.job.as_ref().unwrap();
            (Arc::clone(&job.stop), Arc::clone(&job.stop_requested_by_user))
        };

        let run_state_path_in_thread = req.run_state_path.clone();
        let chunk_index_in_thread = req.chunk_index;
        let overrides_in_thread = req.overrides.clone();
        let stop_honored_in_thread = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_honored_for_joiner = Arc::clone(&stop_honored_in_thread);
        let wav_path_for_joiner = {
            let run_state =
                crate::features::transcription::usecases::load_run_state(&req.run_state_path)?;
            run_state.wav.path
        };
        let on_started_in_thread = req.on_started.clone();
        let on_progress_in_thread = req.on_progress.clone();
        let on_model_download_in_thread = req.on_model_download.clone();
        let on_log_in_thread = req.on_log.clone();
        let on_chunk_in_thread = req.on_chunk.clone();
        let model_resolver_in_thread = std::sync::Arc::clone(&self.ports.model_resolver);
        let engine_in_thread = std::sync::Arc::clone(&self.ports.engine);

        let worker = thread::spawn(move || {
            let mut run_state =
                crate::features::transcription::usecases::load_run_state(&run_state_path_in_thread)?;
            let wav_path = PathBuf::from(&run_state.wav.path);
            if let Some(cb) = on_started_in_thread {
                cb(wav_path.clone());
            }
            ensure_wav_matches(&wav_path, &run_state.wav)?;
            if let Some(cb) = on_log_in_thread.as_ref() {
                cb(LogLevel::Info, "Decoding WAV…".to_string(), Some(wav_path.display().to_string()));
            }
            let audio =
                crate::features::transcription::usecases::load_wav_as_mono_16khz_f32(&wav_path)?;
            let base_options = run_state.base_options.clone();

            let Some(chunk) = run_state.chunks.iter_mut().find(|c| c.index == chunk_index_in_thread) else {
                return Err(AppError::invalid_input(format!("chunk index not found: {chunk_index_in_thread}")));
            };
            chunk.status = ChunkStatus::Pending;
            chunk.error = None;
            chunk.result = None;
            chunk.options_override = overrides_in_thread;
            chunk.options_used = serde_json::Value::Object(serde_json::Map::new());
            crate::features::transcription::usecases::save_run_state_atomic(
                &run_state_path_in_thread,
                &run_state,
            )?;

            // Process only this chunk (no resume override, no start_from_chunk).
            process_pending_chunks(ProcessPendingChunksArgs {
                audio: &audio,
                run_state: &mut run_state,
                run_state_path: run_state_path_in_thread.as_path(),
                base_options: &base_options,
                resume_overrides: serde_json::Value::Null,
                start_from_chunk: Some(chunk_index_in_thread),
                model_resolver: &model_resolver_in_thread,
                engine: &engine_in_thread,
                on_model_download: on_model_download_in_thread.as_ref(),
                on_progress: on_progress_in_thread.as_ref(),
                on_log: on_log_in_thread.as_ref(),
                on_chunk: on_chunk_in_thread.as_ref(),
                stop: &stop,
                stop_honored: &stop_honored_in_thread,
            })
        });

        let inner_for_joiner = Arc::clone(&self.inner);
        let run_state_path_for_joiner = req.run_state_path.clone();
        let on_finished_for_joiner = req.on_finished;

        let joiner = thread::spawn(move || {
            let result: AppResult<Transcript> = match worker.join() {
                Ok(r) => r,
                Err(_) => Err(AppError::infrastructure("transcription thread", "panicked".to_string())),
            };
            finalize_job(
                &inner_for_joiner,
                FinalizeJobCtx {
                    job_id,
                    stop_requested_by_user,
                    stop_honored: stop_honored_for_joiner,
                    run_state_path: run_state_path_for_joiner,
                    wav_path: wav_path_for_joiner,
                },
                result,
                on_finished_for_joiner,
            )
        });

        self.inner.lock().unwrap().job.as_mut().unwrap().joiner = Some(joiner);
        Ok(())
    }
}

fn wav_ref_for_path(path: &PathBuf) -> AppResult<TranscriptionRunWavRef> {
    let meta = std::fs::metadata(path).map_err(|e| AppError::io_path("stat wav", path, e))?;
    let size = meta.len();
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    Ok(TranscriptionRunWavRef {
        path: path.display().to_string(),
        size_bytes: size,
        modified_unix_ms: modified_ms,
    })
}

fn ensure_wav_matches(path: &PathBuf, wav: &TranscriptionRunWavRef) -> AppResult<()> {
    let meta = std::fs::metadata(path).map_err(|e| AppError::io_path("stat wav", path, e))?;
    if meta.len() != wav.size_bytes {
        return Err(AppError::invalid_input("wav file changed (size mismatch)"));
    }
    if wav.modified_unix_ms != 0 {
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        if modified_ms != 0 && modified_ms != wav.modified_unix_ms {
            return Err(AppError::invalid_input("wav file changed (mtime mismatch)"));
        }
    }
    Ok(())
}

struct ProcessPendingChunksArgs<'a> {
    audio: &'a [f32],
    run_state: &'a mut crate::features::transcription::domain::TranscriptionRunState,
    run_state_path: &'a Path,
    base_options: &'a serde_json::Value,
    resume_overrides: serde_json::Value,
    start_from_chunk: Option<u32>,
    model_resolver: &'a std::sync::Arc<dyn crate::features::transcription::ports::ModelResolverPort>,
    engine: &'a std::sync::Arc<dyn crate::features::transcription::ports::TranscriptionEnginePort>,
    on_model_download: Option<&'a crate::features::transcription::OnModelDownloadProgress>,
    on_progress: Option<&'a crate::features::transcription::OnTranscriptionProgress>,
    on_log: Option<&'a crate::features::transcription::OnTranscriptionLog>,
    on_chunk: Option<&'a crate::features::transcription::OnTranscriptionChunk>,
    stop: &'a Arc<std::sync::atomic::AtomicBool>,
    stop_honored: &'a Arc<std::sync::atomic::AtomicBool>,
}

fn process_pending_chunks(args: ProcessPendingChunksArgs<'_>) -> AppResult<Transcript> {
    crate::features::transcription::usecases::validate_override_patch(&args.resume_overrides)?;

    if let Some(cb) = args.on_log {
        cb(LogLevel::Info, "Resolving model…".to_string(), None);
    }

    let base_options_struct: crate::features::transcription::domain::TranscriptionOptions =
        serde_json::from_value(args.base_options.clone())
            .map_err(|e| AppError::invalid_input(format!("base options invalid: {e}")))?;

    let resolved_model = args.model_resolver.resolve_whisper_model(
        &base_options_struct.model,
        args.on_model_download
            .map(|cb| cb.as_ref() as &(dyn Fn(crate::features::transcription::ports::ModelDownloadProgress) + Send + Sync)),
    )?;

    if let Some(cb) = args.on_log {
        cb(
            LogLevel::Info,
            format!("Model ready: {}@{}", resolved_model.repo_id, resolved_model.revision),
            None,
        );
    }

    let total_chunks = u32::try_from(args.run_state.chunks.len()).unwrap_or(u32::MAX);

    for i in 0..args.run_state.chunks.len() {
        if args.stop.load(Ordering::Relaxed) {
            args.stop_honored.store(true, Ordering::Relaxed);
            if let Some(cb) = args.on_log {
                cb(LogLevel::Info, "Cancelling…".to_string(), None);
            }
            break;
        }

        let (start_sample, len_samples, chunk_override) = {
            let chunk = &args.run_state.chunks[i];
            if chunk.status != ChunkStatus::Pending {
                continue;
            }
            if let Some(start) = args.start_from_chunk {
                if chunk.index < start {
                    continue;
                }
            }
            (chunk.start_sample, chunk.len_samples, chunk.options_override.clone())
        };

        let effective_json = crate::features::transcription::usecases::merge_options_json(
            &crate::features::transcription::usecases::merge_options_json(
                args.base_options,
                &args.resume_overrides,
            ),
            &chunk_override,
        );
        let effective_options: crate::features::transcription::domain::TranscriptionOptions =
            serde_json::from_value(effective_json.clone())
                .map_err(|e| AppError::invalid_input(format!("effective options invalid: {e}")))?;

        if effective_options.model.repo_id != base_options_struct.model.repo_id
            || effective_options.model.revision != base_options_struct.model.revision
        {
            return Err(AppError::invalid_input(
                "model override is not supported for resume/redo in this version",
            ));
        }

        let start = usize::try_from(start_sample).unwrap_or(0);
        let end = start
            .saturating_add(len_samples as usize)
            .min(args.audio.len());
        let chunk_audio = &args.audio[start..end];

        if let Some(cb) = args.on_log {
            cb(
                LogLevel::Info,
                format!("Transcribing chunk {}/{}", (i as u32).saturating_add(1), total_chunks),
                None,
            );
        }

        let should_cancel = || args.stop.load(Ordering::Relaxed);
        let resp = args.engine.transcribe(TranscriptionEngineRequest {
            audio_16khz_mono_f32: chunk_audio,
            model: &resolved_model,
            options: &effective_options,
            should_cancel: Some(&should_cancel),
        });

        let mut error_to_return: Option<AppError> = None;
        let mut error_for_chunk_event: Option<(u32, ChunkStatus, String)> = None;

        {
            let chunk = &mut args.run_state.chunks[i];
            chunk.options_used = effective_json;
            match resp {
                Ok(resp) => {
                    chunk.status = ChunkStatus::Done;
                    chunk.result = Some(resp.transcript.clone().into());
                    chunk.error = None;
                }
                Err(AppError::Cancelled { .. }) => {
                    args.stop_honored.store(true, Ordering::Relaxed);
                    break;
                }
                Err(e) => {
                    chunk.status = ChunkStatus::Error;
                    let msg = e.to_string();
                    chunk.error = Some(msg.clone());
                    chunk.result = None;
                    error_for_chunk_event = Some((chunk.index, chunk.status, msg));
                    error_to_return = Some(e);
                }
            }
        }

        if let Some(e) = error_to_return {
            crate::features::transcription::usecases::save_run_state_atomic(
                args.run_state_path,
                args.run_state,
            )?;
            if let (Some(cb), Some((idx, status, msg))) = (args.on_chunk, error_for_chunk_event) {
                cb(idx, status, String::new(), Some(msg));
            }
            return Err(e);
        }

        crate::features::transcription::usecases::save_run_state_atomic(
            args.run_state_path,
            args.run_state,
        )?;

        if let Some(cb) = args.on_chunk {
            let chunk = &args.run_state.chunks[i];
            let text = chunk
                .result
                .as_ref()
                .map(|r| r.text.clone())
                .unwrap_or_default();
            cb(chunk.index, chunk.status, text, chunk.error.clone());
        }

        let done_chunks = args
            .run_state
            .chunks
            .iter()
            .filter(|c| c.status == ChunkStatus::Done)
            .count() as u32;
        if let Some(cb) = args.on_progress {
            cb(TranscriptionService::progress_for(done_chunks, total_chunks));
        }

    }

    let final_txt_path = args.run_state_path.with_extension("final.txt");
    if let Some(cb) = args.on_log {
        cb(LogLevel::Info, "Finalizing transcript…".to_string(), None);
    }
    crate::features::transcription::usecases::generate_final_txt_if_complete(
        args.run_state_path,
        args.run_state,
        &final_txt_path,
    )?;

    merge_run_state_to_transcript(args.run_state)
}

fn merge_run_state_to_transcript(
    state: &crate::features::transcription::domain::TranscriptionRunState,
) -> AppResult<Transcript> {
    let return_timestamps = state
        .base_options
        .get("return_timestamps")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if return_timestamps {
        let sr = state.chunking.sample_rate_hz.max(1) as f32;
        let overlap_s = state.chunking.overlap_s.max(0.0);
        let cutoff_delta_s = overlap_s / 2.0;

        let mut merged_segments: Vec<crate::features::transcription::domain::Segment> = Vec::new();
        let mut last_end_s: f32 = 0.0;

        for chunk in &state.chunks {
            let Some(result) = chunk.result.as_ref() else {
                continue;
            };
            let Some(segs) = result.segments.as_ref() else {
                continue;
            };
            let chunk_offset_s = chunk.start_sample as f32 / sr;
            let cutoff_s = (last_end_s - cutoff_delta_s).max(0.0);
            for mut s in segs.clone() {
                s.t0_s += chunk_offset_s;
                s.t1_s += chunk_offset_s;
                if s.t1_s <= cutoff_s {
                    continue;
                }
                last_end_s = last_end_s.max(s.t1_s);
                merged_segments.push(s);
            }
        }

        let text = merged_segments
            .iter()
            .map(|s| s.text.trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");

        Ok(Transcript {
            text,
            segments: Some(merged_segments),
        })
    } else {
        let mut out = String::new();
        for chunk in &state.chunks {
            let Some(result) = chunk.result.as_ref() else {
                continue;
            };
            let next = result.text.trim();
            if next.is_empty() {
                continue;
            }
            if out.is_empty() {
                out.push_str(next);
            } else {
                out.push('\n');
                out.push_str(next);
            }
        }
        Ok(Transcript {
            text: out,
            segments: None,
        })
    }
}

fn finalize_job(
    inner_for_joiner: &Arc<std::sync::Mutex<crate::features::transcription::state::Inner>>,
    ctx: FinalizeJobCtx,
    result: AppResult<Transcript>,
    on_finished: Option<crate::features::transcription::OnTranscriptionFinished>,
) {
    let (state_to_emit, cancelled) = {
        let mut inner = inner_for_joiner.lock().unwrap();
        let Some(job) = inner.job.as_ref() else {
            return;
        };
        if job.id != ctx.job_id {
            return;
        }

        inner.job = None;
        let cancelled =
            ctx.stop_requested_by_user.load(Ordering::Relaxed) && ctx.stop_honored.load(Ordering::Relaxed);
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
                message: e.to_string(),
            },
        };
        (inner.state.clone(), cancelled)
    };

    if let Some(cb) = on_finished {
        cb(
            state_to_emit,
            if cancelled {
                Some(ctx.run_state_path)
            } else {
                None
            },
        );
    }
}
