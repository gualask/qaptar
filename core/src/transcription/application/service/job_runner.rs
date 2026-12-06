use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::shared::kernel::diagnostic::debug_log;
use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    RunStorePort, TranscriptionEngineRequest, TranscriptionPorts,
};
use crate::transcription::application::types::{
    OnModelDownloadProgress, OnTranscriptionChunk, OnTranscriptionEvent, OnTranscriptionFinished,
    OnTranscriptionProgress, OnTranscriptionStarted, TranscriptionState,
};
use crate::transcription::domain::resolve_parakeet_choice;
use crate::transcription::domain::{
    ChunkStatus, Transcript, TranscriptionOptions, TranscriptionOptionsPatch,
    TranscriptionRunChunking, TranscriptionRunState, TranscriptionRunWavRef,
};
use crate::transcription::domain::{RunError, TranscriptionEvent, final_text_if_complete};

use super::TranscriptionService;

const SAMPLE_RATE_HZ: u32 = 16_000;
const DEFAULT_CHUNK_LEN_S: f32 = 30.0;
const DEFAULT_OVERLAP_S: f32 = 3.0;
const TRANSCRIPTION_DEBUG_COMPONENT: &str = "transcription";

pub(super) struct WorkerCallbacks {
    pub on_started: Option<OnTranscriptionStarted>,
    pub on_progress: Option<OnTranscriptionProgress>,
    pub on_model_download: Option<OnModelDownloadProgress>,
    pub on_event: Option<OnTranscriptionEvent>,
    pub on_chunk: Option<OnTranscriptionChunk>,
}

struct RunStartNewArgs<'a> {
    wav_path: PathBuf,
    run_state_path: PathBuf,
    base_options: TranscriptionOptions,
    chunk_len_s: f32,
    overlap_s: f32,
    callbacks: WorkerCallbacks,
    ports: TranscriptionPorts,
    stop: &'a Arc<AtomicBool>,
    stop_honored: &'a Arc<AtomicBool>,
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
        overrides: TranscriptionOptionsPatch,
        start_from_chunk: Option<u32>,
    },
    RedoOne {
        run_state_path: PathBuf,
        chunk_index: u32,
        overrides: TranscriptionOptionsPatch,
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
    resume_overrides: TranscriptionOptionsPatch,
    start_from_chunk: Option<u32>,
    ports: &'a TranscriptionPorts,
    on_model_download: Option<&'a OnModelDownloadProgress>,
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
                debug_log::start_session_for_wav(&wav_path);
                if let Some(cb) = &on_started {
                    cb(wav_path);
                }
            })),
            on_event: Some(Arc::new(move |event: TranscriptionEvent| {
                debug_log::event(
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
    callbacks: WorkerCallbacks,
    ports: TranscriptionPorts,
    stop: &Arc<AtomicBool>,
    stop_honored: &Arc<AtomicBool>,
) -> AppResult<Transcript> {
    let callbacks = callbacks.with_debug_log();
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
            callbacks,
            ports,
            stop,
            stop_honored,
        }),
        RunWorkerMode::Resume {
            run_state_path,
            overrides,
            start_from_chunk,
        } => run_resume(
            run_state_path,
            overrides,
            start_from_chunk,
            callbacks,
            ports,
            stop,
            stop_honored,
        ),
        RunWorkerMode::RedoOne {
            run_state_path,
            chunk_index,
            overrides,
        } => run_redo_one(
            run_state_path,
            chunk_index,
            overrides,
            callbacks,
            ports,
            stop,
            stop_honored,
        ),
    }
}

pub(super) fn wav_path_for_run_state(
    run_store: &dyn RunStorePort,
    run_state_path: &Path,
) -> AppResult<String> {
    Ok(run_store.load(run_state_path)?.wav.path)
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
        Ok(_) if cancelled => debug_log::end_session_for_wav(
            &ctx.wav_path,
            "info",
            "finished",
            &[("outcome", "cancelled")],
        ),
        Ok(_) => debug_log::end_session_for_wav(
            &ctx.wav_path,
            "info",
            "finished",
            &[("outcome", "completed")],
        ),
        Err(error) => debug_log::end_session_for_wav(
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
        callbacks,
        ports,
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
        resume_overrides: TranscriptionOptionsPatch::default(),
        start_from_chunk: None,
        ports: &ports,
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
    overrides: TranscriptionOptionsPatch,
    start_from_chunk: Option<u32>,
    callbacks: WorkerCallbacks,
    ports: TranscriptionPorts,
    stop: &Arc<AtomicBool>,
    stop_honored: &Arc<AtomicBool>,
) -> AppResult<Transcript> {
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
        resume_overrides: overrides,
        start_from_chunk,
        ports: &ports,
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
    overrides: TranscriptionOptionsPatch,
    callbacks: WorkerCallbacks,
    ports: TranscriptionPorts,
    stop: &Arc<AtomicBool>,
    stop_honored: &Arc<AtomicBool>,
) -> AppResult<Transcript> {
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
    chunk.options_override = overrides;
    chunk.options_used = base_options.clone();
    ports.run_store.save(&run_state_path, &run_state)?;

    process_pending_chunks(ProcessPendingChunksArgs {
        audio: &audio,
        run_state: &mut run_state,
        run_state_path: run_state_path.as_path(),
        base_options: &base_options,
        resume_overrides: TranscriptionOptionsPatch::default(),
        start_from_chunk: Some(chunk_index),
        ports: &ports,
        on_model_download: callbacks.on_model_download.as_ref(),
        on_progress: callbacks.on_progress.as_ref(),
        on_event: callbacks.on_event.as_ref(),
        on_chunk: callbacks.on_chunk.as_ref(),
        stop,
        stop_honored,
    })
}

fn process_pending_chunks(args: ProcessPendingChunksArgs<'_>) -> AppResult<Transcript> {
    crate::transcription::domain::validate_override_patch(&args.resume_overrides)?;

    if let Some(cb) = args.on_event {
        cb(TranscriptionEvent::ResolvingModel);
    }

    let base_options = args.base_options.clone();
    let resume_options = crate::transcription::domain::apply_options_patch(
        args.base_options,
        &args.resume_overrides,
    )?;
    ensure_model_not_overridden(&base_options, &resume_options)?;

    let parakeet_choice = resolve_parakeet_choice(
        base_options.parakeet_tdt.encoder_backend,
        base_options.parakeet_tdt.precision_override,
        &args.ports.hardware.capabilities(),
    );
    let resolve_options = crate::transcription::application::ports::ResolveModelOptions {
        parakeet_precision: Some(parakeet_choice.precision),
    };
    let resolved_model = args.ports.model_resolver.resolve_model(
        &base_options.model,
        resolve_options,
        args.on_model_download.map(|cb| {
            cb.as_ref()
                as &(
                     dyn Fn(crate::transcription::application::ports::ModelDownloadProgress)
                         + Send
                         + Sync
                 )
        }),
    )?;

    if let Some(cb) = args.on_event {
        cb(TranscriptionEvent::ModelReady {
            repo_id: resolved_model.repo_id().to_string(),
            revision: resolved_model.revision().to_string(),
        });
    }

    let total_chunks = u32::try_from(args.run_state.chunks.len()).unwrap_or(u32::MAX);
    let mut kv_cache_warning_emitted = false;

    for i in 0..args.run_state.chunks.len() {
        if args.stop.load(Ordering::Relaxed) {
            args.stop_honored.store(true, Ordering::Relaxed);
            if let Some(cb) = args.on_event {
                cb(TranscriptionEvent::Cancelling);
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
            (
                chunk.start_sample,
                chunk.len_samples,
                chunk.options_override.clone(),
            )
        };

        let effective_options =
            crate::transcription::domain::apply_options_patch(&resume_options, &chunk_override)?;
        ensure_model_not_overridden(&base_options, &effective_options)?;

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
        let resp = args.ports.engine.transcribe(TranscriptionEngineRequest {
            audio_16khz_mono_f32: chunk_audio,
            model: &resolved_model,
            options: &effective_options,
            should_cancel: Some(&should_cancel),
        });

        let mut error_to_return: Option<AppError> = None;
        let mut error_for_chunk_event: Option<(u32, ChunkStatus, String)> = None;
        {
            let chunk = &mut args.run_state.chunks[i];
            chunk.options_used = effective_options.clone();
            match resp {
                Ok(resp) => {
                    emit_engine_warnings(
                        args.on_event,
                        &resp.warnings,
                        &mut kv_cache_warning_emitted,
                    );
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
                    if let Some(cb) = args.on_event {
                        cb(TranscriptionEvent::ChunkFailed {
                            number: (i as u32).saturating_add(1),
                            total: total_chunks,
                            error: msg.clone(),
                        });
                    }
                    chunk.error = Some(msg.clone());
                    chunk.result = None;
                    error_for_chunk_event = Some((chunk.index, chunk.status, msg));
                    error_to_return = Some(e);
                }
            }
        }

        if let Some(e) = error_to_return {
            args.ports
                .run_store
                .save(args.run_state_path, args.run_state)?;
            if let (Some(cb), Some((idx, status, msg))) = (args.on_chunk, error_for_chunk_event) {
                cb(idx, status, String::new(), Some(msg));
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
            cb(chunk.index, chunk.status, text, chunk.error.clone());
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
    if let Some(text) = final_text_if_complete(args.run_state)? {
        args.ports
            .run_store
            .write_final_text(&final_txt_path, &text)?;
    }

    merge_run_state_to_transcript(args.run_state)
}

fn emit_engine_warnings(
    on_event: Option<&OnTranscriptionEvent>,
    warnings: &[String],
    kv_cache_warning_emitted: &mut bool,
) {
    if warnings.is_empty() {
        return;
    }
    let debug_enabled = crate::shared::kernel::diagnostic::debug_log::is_enabled();

    for warning in warnings {
        if is_kv_cache_warning(warning) {
            if debug_enabled {
                crate::shared::kernel::diagnostic::debug_log::event(
                    "warn",
                    TRANSCRIPTION_DEBUG_COMPONENT,
                    warning,
                    &[],
                );
            }
            if !*kv_cache_warning_emitted {
                if let Some(cb) = on_event {
                    cb(TranscriptionEvent::KvCacheFallback);
                }
                *kv_cache_warning_emitted = true;
            }
            continue;
        }
        if let Some(cb) = on_event {
            cb(TranscriptionEvent::EngineWarning(warning.clone()));
        }
    }
}

fn is_kv_cache_warning(message: &str) -> bool {
    message.contains("decoder_with_past") || message.contains("KV-cache")
}

fn ensure_model_not_overridden(
    base: &TranscriptionOptions,
    candidate: &TranscriptionOptions,
) -> AppResult<()> {
    if candidate.model.repo_id != base.model.repo_id
        || candidate.model.revision != base.model.revision
    {
        return Err(AppError::invalid_input(
            "model override is not supported during resume/redo",
        ));
    }
    Ok(())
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

fn merge_run_state_to_transcript(state: &TranscriptionRunState) -> AppResult<Transcript> {
    if state.base_options.return_timestamps {
        Ok(crate::transcription::domain::merge_timestamped_chunks(
            state,
        ))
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

#[cfg(test)]
mod tests {
    use super::ensure_model_not_overridden;
    use crate::transcription::domain::{ModelRef, TranscriptionOptions};

    fn opts(repo_id: &str, revision: Option<&str>) -> TranscriptionOptions {
        TranscriptionOptions {
            model: ModelRef {
                repo_id: repo_id.to_string(),
                revision: revision.map(|v| v.to_string()),
            },
            language: Some("it".to_string()),
            return_timestamps: false,
            max_new_tokens: 256,
            cpu_threads: 0,
            parakeet_tdt: Default::default(),
        }
    }

    #[test]
    fn overlap_midpoint_keeps_repetitions_and_assigns_ties_to_the_right() {
        use crate::transcription::domain::new_run_state;
        use crate::transcription::domain::{
            Segment, TranscriptionChunkResult, TranscriptionRunChunking, TranscriptionRunWavRef,
        };

        let mut options = opts("test", None);
        options.return_timestamps = true;
        let mut state = new_run_state(
            TranscriptionRunWavRef {
                path: "test.wav".into(),
                size_bytes: 0,
                modified_unix_ms: 0,
            },
            TranscriptionRunChunking {
                sample_rate_hz: 4,
                chunk_len_s: 4.0,
                overlap_s: 2.0,
            },
            options,
            vec![(0, 16), (8, 12)],
        );
        let chunk_result = |words: &[(f32, &str)]| TranscriptionChunkResult {
            text: words
                .iter()
                .map(|(_, text)| *text)
                .collect::<Vec<_>>()
                .join(" "),
            segments: Some(
                words
                    .iter()
                    .map(|&(center, text)| Segment {
                        t0_s: center - 0.125,
                        t1_s: center + 0.125,
                        text: text.into(),
                    })
                    .collect(),
            ),
        };
        state.chunks[0].result = Some(chunk_result(&[
            (0.25, "prima"),
            (2.5, "sì"),
            (3.0, "errata"),
            (3.5, "sì"),
        ]));
        state.chunks[1].result = Some(chunk_result(&[
            (0.5, "sì"),
            (1.0, "anche"),
            (1.5, "sì"),
            (2.75, "fine"),
        ]));
        let transcript = super::merge_run_state_to_transcript(&state).unwrap();
        assert_eq!(transcript.text, "prima sì anche sì fine");
        let segments = transcript.segments.unwrap();
        assert_eq!((segments[2].t0_s, segments[2].t1_s), (2.875, 3.125));

        state.base_options.return_timestamps = false;
        let plain = super::merge_run_state_to_transcript(&state).unwrap();
        assert_eq!(plain.text, "prima sì errata sì\nsì anche sì fine");
        assert!(plain.segments.is_none());
    }

    #[test]
    fn ensure_model_not_overridden_accepts_same_model() {
        let base = opts("istupakov/parakeet-tdt-0.6b-v3-onnx", Some("main"));
        let same = opts("istupakov/parakeet-tdt-0.6b-v3-onnx", Some("main"));
        assert!(ensure_model_not_overridden(&base, &same).is_ok());
    }

    #[test]
    fn ensure_model_not_overridden_rejects_model_changes() {
        let base = opts("istupakov/parakeet-tdt-0.6b-v3-onnx", Some("main"));
        let other_repo = opts("some-org/other-model-onnx", Some("main"));
        let other_rev = opts("istupakov/parakeet-tdt-0.6b-v3-onnx", Some("v2"));

        assert!(ensure_model_not_overridden(&base, &other_repo).is_err());
        assert!(ensure_model_not_overridden(&base, &other_rev).is_err());
    }
}
