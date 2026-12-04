pub mod messages;

use std::{path::PathBuf, sync::Arc};

use qaptar_core::shared::kernel::logging::AppLogStore;
use qaptar_core::transcription::{
    OnModelDownloadProgress, OnTranscriptionChunk, OnTranscriptionEvent, OnTranscriptionFinished,
    OnTranscriptionProgress, RedoChunkTranscriptionRequest, RestartOutcome,
    ResumeTranscriptionRequest, StartOutcome, StartTranscriptionRequest, TranscriptionDefaults,
    TranscriptionState,
    domain::{ChunkStatus, final_text_path},
};
use rune::{AppHandle, FileDialogOptions, Tx};

use crate::{maintenance::Action, state::State, ui::errors::UserText};

pub struct ChunkPreview {
    pub status: ChunkStatus,
    pub text: String,
    pub error: Option<String>,
}

pub enum Progress {
    Preparing,
    Download(qaptar_core::transcription::application::ports::ModelDownloadProgress),
    Chunks(qaptar_core::transcription::TranscriptionProgress),
}

pub fn choose_wav(_: &mut State, tx: &mut Tx) {
    tx.open_file(
        FileDialogOptions {
            title: "Scegli un WAV".into(),
            ..Default::default()
        }
        .filter("Audio WAV", &["wav"]),
        |state: &mut State, answer, _| {
            if state.transcribing() {
                return;
            }
            match answer {
                Ok(Some(path)) => state.select_wav(path),
                Ok(None) => {}
                Err(error) => state.fail(error),
            }
        },
    );
}

pub fn start(state: &mut State, _: &mut Tx) {
    let Some(request) = start_request(state) else {
        return;
    };
    match state.asr.start(request) {
        Ok(StartOutcome::Started { run_state_path }) => job_started(state, run_state_path),
        Ok(StartOutcome::Existing { run_state_path }) => {
            state.refresh_runs();
            state.select_run(run_state_path);
        }
        Err(error) => state.fail(error),
    }
}

/// A new run for the selected WAV, with the session's options or the saved ones.
fn start_request(state: &State) -> Option<StartTranscriptionRequest> {
    if state.transcribing() {
        return None;
    }
    let (Some(wav), Some(settings), Some(window)) = (&state.wav, &state.settings, &state.window)
    else {
        return None;
    };
    let defaults: TranscriptionDefaults = state
        .session_transcription
        .clone()
        .unwrap_or_else(|| settings.transcription.get());
    let (progress, download, chunk, finished) = callbacks(window);
    Some(StartTranscriptionRequest {
        wav_path: wav.clone(),
        defaults,
        on_started: None,
        on_progress: Some(progress),
        on_model_download: Some(download),
        on_event: Some(event_callback(window)),
        on_chunk: Some(chunk),
        on_finished: Some(finished),
    })
}

pub fn request_restart(state: &mut State, _: &mut Tx) {
    if state.run_needs_recovery
        && let Some(path) = state.run.clone()
    {
        state.confirmation = Some(Action::RestartRun(path));
    }
}

pub fn restart(state: &mut State, _: &mut Tx, path: PathBuf) {
    if !state.run_needs_recovery || state.run.as_ref() != Some(&path) {
        return;
    }
    let (Some(wav), Some(request)) = (state.wav.clone(), start_request(state)) else {
        return;
    };
    match state.asr.restart(&path, request) {
        Ok(RestartOutcome::Intact) => state.select_run(path),
        Ok(RestartOutcome::Restarted { archive }) => {
            state.select_wav(wav);
            state.refresh_runs();
            job_started(state, path);
            state.message = Some(format!("Checkpoint archiviato in {}.", archive.display()));
        }
        Err(error) => state.fail(error),
    }
}

pub fn resume(state: &mut State, _: &mut Tx) {
    if state.transcribing() {
        return;
    }
    let (Some(path), Some(window)) = (state.run.clone(), &state.window) else {
        return;
    };
    let (progress, download, chunk, finished) = callbacks(window);
    let result = state.asr.resume(ResumeTranscriptionRequest {
        run_state_path: path.clone(),
        overrides: Default::default(),
        start_from_chunk: None,
        on_started: None,
        on_progress: Some(progress),
        on_model_download: Some(download),
        on_event: Some(event_callback(window)),
        on_chunk: Some(chunk),
        on_finished: Some(finished),
    });
    job_requested(state, result, path);
}

pub fn redo(state: &mut State, index: u32) {
    if state.transcribing() {
        return;
    }
    let (Some(path), Some(window)) = (state.run.clone(), &state.window) else {
        return;
    };
    let (progress, download, chunk, finished) = callbacks(window);
    let result = state.asr.redo_chunk(RedoChunkTranscriptionRequest {
        run_state_path: path.clone(),
        chunk_index: index,
        overrides: Default::default(),
        on_started: None,
        on_progress: Some(progress),
        on_model_download: Some(download),
        on_event: Some(event_callback(window)),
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
            Err(error) => state.fail(error),
        },
    );
}

pub fn cancel(state: &mut State, _: &mut Tx) {
    let result = state.asr.cancel();
    state.report(result);
}

pub fn copy(state: &mut State, tx: &mut Tx) {
    if let Some(text) = &state.transcript {
        tx.copy_then(text, |state: &mut State, result, _| match result {
            Ok(()) => state.message = Some("Testo copiato.".into()),
            Err(error) => state.fail(error),
        });
    }
}

pub fn open_txt(state: &mut State, tx: &mut Tx) {
    if let Some(path) = &state.run {
        let result = tx.open_path(final_text_path(path));
        state.report(result);
    }
}

fn job_requested(
    state: &mut State,
    result: qaptar_core::shared::kernel::error::AppResult<()>,
    path: PathBuf,
) {
    if result.is_ok() {
        job_started(state, path);
    }
    state.report(result);
}

fn job_started(state: &mut State, run_state_path: PathBuf) {
    state.progress = Some(Progress::Preparing);
    state.run = Some(run_state_path);
}

fn callbacks(
    window: &AppHandle<State>,
) -> (
    OnTranscriptionProgress,
    OnModelDownloadProgress,
    OnTranscriptionChunk,
    OnTranscriptionFinished,
) {
    let handle = window.clone();
    let progress = Arc::new(
        move |progress: qaptar_core::transcription::TranscriptionProgress| {
            handle.update(move |state, _| {
                if state.transcribing() {
                    state.progress = Some(Progress::Chunks(progress));
                }
            });
        },
    );
    let handle = window.clone();
    let download = Arc::new(
        move |progress: qaptar_core::transcription::application::ports::ModelDownloadProgress| {
            handle.update(move |state, _| {
                if state.transcribing() {
                    state.progress = Some(Progress::Download(progress));
                }
            });
        },
    );
    let handle = window.clone();
    let chunk = Arc::new(move |index, status, text, error| {
        handle.update(move |state, _| {
            if state.transcribing() {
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
    let finished = Arc::new(move |result, path: PathBuf| {
        handle.update(move |state, _| {
            state.progress = None;
            let message = match result {
                TranscriptionState::Completed { .. } => None,
                TranscriptionState::Cancelled { .. } => {
                    Some("Trascrizione interrotta. Puoi riprendere dal checkpoint.".into())
                }
                TranscriptionState::Error { error, .. } => Some(error.as_ref().user_text()),
                _ => None,
            };
            state.refresh_runs();
            if state.asr.run_exists(&path) {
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

fn event_callback(window: &AppHandle<State>) -> OnTranscriptionEvent {
    let handle = window.clone();
    Arc::new(move |event| {
        handle.update(move |state, _| {
            state.asr.append_log_entry(
                event.level(),
                messages::event_text(&event),
                messages::event_path(&event),
            );
        });
    })
}
