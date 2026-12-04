use std::{path::PathBuf, sync::Arc};

use qaptar_core::features::transcription::{
    OnModelDownloadProgress, OnTranscriptionChunk, OnTranscriptionFinished, OnTranscriptionLog,
    OnTranscriptionProgress, RedoChunkTranscriptionRequest, ResumeTranscriptionRequest,
    StartTranscriptionRequest, TranscriptionState,
    domain::{ChunkStatus, ModelRef, ParakeetTdtTuning, SkipLowLevelAudio, TranscriptionOptions},
    usecases::{archive_run_files, compute_run_state_path, load_run_state},
};
use qaptar_core::shared::{
    kernel::{error::AppError, logging::AppLogStore},
    settings_service::TranscriptionDefaults,
};
use rune::{AppHandle, FileDialogOptions, Tx};

use crate::{maintenance::Action, state::State};

pub struct ChunkPreview {
    pub status: ChunkStatus,
    pub text: String,
    pub error: Option<String>,
}

pub enum Progress {
    Preparing,
    Download(qaptar_core::features::transcription::ports::ModelDownloadProgress),
    Chunks(qaptar_core::features::transcription::TranscriptionProgress),
}

pub fn choose_wav(_: &mut State, tx: &mut Tx) {
    tx.open_file(
        FileDialogOptions {
            title: "Scegli un WAV".into(),
            ..Default::default()
        }
        .filter("Audio WAV", &["wav"]),
        |state: &mut State, answer, _| {
            if state.transcribing {
                return;
            }
            match answer {
                Ok(Some(path)) => state.select_wav(path),
                Ok(None) => {}
                Err(error) => state.message = Some(error.to_string()),
            }
        },
    );
}

pub fn start(state: &mut State, _: &mut Tx) {
    if state.transcribing {
        return;
    }
    let (Some(wav), Some(dir), Some(settings), Some(window)) = (
        &state.wav,
        &state.profile_dir,
        &state.settings,
        &state.window,
    ) else {
        return;
    };
    let run_path = match compute_run_state_path(dir, wav) {
        Ok(path) => path,
        Err(error) => {
            state.message = Some(error.to_string());
            return;
        }
    };
    if run_path.exists() {
        state.refresh_runs();
        state.select_run(run_path);
        return;
    }
    let defaults = state
        .session_transcription
        .clone()
        .unwrap_or_else(|| settings.get().transcription_defaults);
    let (progress, download, chunk, finished) = callbacks(window, run_path.clone());
    let result = state.asr.start(StartTranscriptionRequest {
        wav_path: wav.clone(),
        run_state_path: run_path.clone(),
        options: options(&defaults),
        chunk_len_s: defaults.chunk_len_s,
        overlap_s: defaults.overlap_s,
        on_started: None,
        on_progress: Some(progress),
        on_model_download: Some(download),
        on_log: Some(log_callback(window)),
        on_chunk: Some(chunk),
        on_finished: Some(finished),
    });
    job_requested(state, result, run_path);
}

pub fn can_restart_run(error: &AppError) -> bool {
    use std::io::ErrorKind::{InvalidData, NotFound};
    matches!(error, AppError::InvalidInput { .. })
        || matches!(
            error,
            AppError::IoPath { source, .. } if matches!(source.kind(), InvalidData | NotFound)
        )
}

pub fn request_restart(state: &mut State, _: &mut Tx) {
    if state.run_needs_recovery
        && let Some(path) = state.run.clone()
    {
        state.confirmation = Some(Action::RestartRun(path));
    }
}

pub fn restart(state: &mut State, tx: &mut Tx, path: PathBuf) {
    let (Some(wav), Some(profile)) = (&state.wav, &state.profile_dir) else {
        return;
    };
    if !state.run_needs_recovery || state.run.as_ref() != Some(&path) {
        return;
    }
    match compute_run_state_path(profile, wav) {
        Ok(expected) if expected == path => {}
        Ok(_) => {
            state.message = Some("Il checkpoint selezionato appartiene a un altro WAV.".into());
            return;
        }
        Err(error) => {
            state.message = Some(error.to_string());
            return;
        }
    }
    match load_run_state(&path) {
        Ok(_) => {
            state.select_run(path);
            return;
        }
        Err(error) if can_restart_run(&error) => {}
        Err(error) => {
            state.message = Some(error.to_string());
            return;
        }
    }
    match archive_run_files(&path) {
        Ok(archive) => {
            state.select_wav(wav.clone());
            state.refresh_runs();
            start(state, tx);
            if state.message.is_none() {
                state.message = Some(format!("Checkpoint archiviato in {}.", archive.display()));
            }
        }
        Err(error) => state.message = Some(error.to_string()),
    }
}

pub fn resume(state: &mut State, _: &mut Tx) {
    if state.transcribing {
        return;
    }
    let (Some(path), Some(window)) = (state.run.clone(), &state.window) else {
        return;
    };
    let (progress, download, chunk, finished) = callbacks(window, path.clone());
    let result = state.asr.resume(ResumeTranscriptionRequest {
        run_state_path: path.clone(),
        overrides: Default::default(),
        start_from_chunk: None,
        on_started: None,
        on_progress: Some(progress),
        on_model_download: Some(download),
        on_log: Some(log_callback(window)),
        on_chunk: Some(chunk),
        on_finished: Some(finished),
    });
    job_requested(state, result, path);
}

pub fn redo(state: &mut State, index: u32) {
    if state.transcribing {
        return;
    }
    let (Some(path), Some(window)) = (state.run.clone(), &state.window) else {
        return;
    };
    let (progress, download, chunk, finished) = callbacks(window, path.clone());
    let result = state.asr.redo_chunk(RedoChunkTranscriptionRequest {
        run_state_path: path.clone(),
        chunk_index: index,
        overrides: Default::default(),
        on_started: None,
        on_progress: Some(progress),
        on_model_download: Some(download),
        on_log: Some(log_callback(window)),
        on_chunk: Some(chunk),
        on_finished: Some(finished),
    });
    job_requested(state, result, path);
}

pub fn export_txt(state: &mut State, tx: &mut Tx) {
    let Some(text) = state.transcript.clone() else {
        return;
    };
    let file_name = state
        .wav
        .as_deref()
        .and_then(|path| path.file_stem())
        .and_then(|stem| stem.to_str())
        .map(|stem| format!("{stem}.txt"));
    tx.save_file(
        FileDialogOptions {
            title: "Esporta trascrizione".into(),
            file_name,
            ..Default::default()
        }
        .filter("Testo", &["txt"]),
        move |state: &mut State, answer, _| match answer {
            Ok(Some(path)) => state.report(std::fs::write(path, text)),
            Ok(None) => {}
            Err(error) => state.message = Some(error.to_string()),
        },
    );
}

pub fn cancel(state: &mut State, _: &mut Tx) {
    let result = state.asr.cancel().map(|_| ());
    state.cancelling = state.transcribing && result.is_ok();
    state.report(result);
}

pub fn copy(state: &mut State, tx: &mut Tx) {
    if let Some(text) = &state.transcript {
        tx.copy_then(text, |state: &mut State, result, _| match result {
            Ok(()) => state.message = Some("Testo copiato.".into()),
            Err(error) => state.message = Some(format!("Copia: {error:?}")),
        });
    }
}

pub fn open_txt(state: &mut State, tx: &mut Tx) {
    if let Some(path) = &state.run {
        let result = tx.open_path(path.with_extension("final.txt"));
        state.report(result);
    }
}

fn job_requested(
    state: &mut State,
    result: qaptar_core::shared::kernel::error::AppResult<()>,
    path: PathBuf,
) {
    if result.is_ok() {
        state.transcribing = true;
        state.cancelling = false;
        state.progress = Some(Progress::Preparing);
        state.run = Some(path);
    }
    state.report(result);
}

fn callbacks(
    window: &AppHandle<State>,
    requested_path: PathBuf,
) -> (
    OnTranscriptionProgress,
    OnModelDownloadProgress,
    OnTranscriptionChunk,
    OnTranscriptionFinished,
) {
    let handle = window.clone();
    let progress = Arc::new(
        move |progress: qaptar_core::features::transcription::TranscriptionProgress| {
            handle.update(move |state, _| {
                if state.transcribing {
                    state.progress = Some(Progress::Chunks(progress));
                }
            });
        },
    );
    let handle = window.clone();
    let download = Arc::new(
        move |progress: qaptar_core::features::transcription::ports::ModelDownloadProgress| {
            handle.update(move |state, _| {
                if state.transcribing {
                    state.progress = Some(Progress::Download(progress));
                }
            });
        },
    );
    let handle = window.clone();
    let chunk = Arc::new(move |index, status, text, error| {
        handle.update(move |state, _| {
            if state.transcribing {
                state.chunks.insert(
                    index,
                    ChunkPreview {
                        status,
                        text,
                        error,
                    },
                );
            }
        });
    });
    let handle = window.clone();
    let finished = Arc::new(move |result, path: Option<PathBuf>| {
        let path = path.unwrap_or_else(|| requested_path.clone());
        handle.update(move |state, _| {
            state.transcribing = false;
            state.cancelling = false;
            state.progress = None;
            let message = match result {
                TranscriptionState::Completed { .. } => None,
                TranscriptionState::Cancelled { .. } => {
                    Some("Trascrizione interrotta. Puoi riprendere dal checkpoint.".into())
                }
                TranscriptionState::Error { message, .. } => Some(message),
                _ => None,
            };
            state.refresh_runs();
            if path.is_file() {
                state.select_run(path);
            } else {
                state.run = None;
                state.run_needs_recovery = false;
                state.chunks.clear();
            }
            if message.is_some() {
                state.message = message;
            }
        });
    });
    (progress, download, chunk, finished)
}

fn log_callback(window: &AppHandle<State>) -> OnTranscriptionLog {
    let handle = window.clone();
    Arc::new(move |level, message, path| {
        handle.update(move |state, _| {
            state.asr.append_log_entry(level, message, path);
        });
    })
}

fn options(defaults: &TranscriptionDefaults) -> TranscriptionOptions {
    let tuning = &defaults.parakeet_tdt;
    TranscriptionOptions {
        model: ModelRef {
            repo_id: defaults.model_repo_id.clone(),
            revision: defaults.model_revision.clone(),
        },
        language: defaults.language.clone(),
        return_timestamps: defaults.return_timestamps,
        max_new_tokens: 256,
        cpu_threads: defaults.cpu_threads,
        parakeet_tdt: ParakeetTdtTuning {
            skip_low_level: SkipLowLevelAudio {
                enabled: tuning.skip_low_level_enabled,
                rms_threshold: tuning.skip_low_level_rms_threshold,
                peak_abs_threshold: tuning.skip_low_level_peak_abs_threshold,
            },
            drop_punct_only: tuning.drop_punct_only,
            encoder_backend: tuning.encoder_backend,
            precision_override: tuning.precision_override,
        },
    }
}
