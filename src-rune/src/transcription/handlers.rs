use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use qaptar_core::shared::kernel::{
    error::{AppError, AppResult},
    logging::AppLogStore,
};
use qaptar_core::transcription::{
    ModelProgress, OnModelProgress, OnTranscriptionChunk, OnTranscriptionEvent,
    OnTranscriptionFinished, OnTranscriptionProgress, RedoChunkTranscriptionRequest,
    RestartOutcome, ResumeTranscriptionRequest, StartOutcome, StartTranscriptionRequest,
    TranscriptionProgress, TranscriptionState,
    domain::{KEEP_RECENT_RUNS, final_text_path},
};
use rune::{AppHandle, FileDialogOptions, Tx};

use super::{
    ChunkPreview, Progress, TranscriptionHost, TranscriptionScreen, messages, model_handlers,
};
use crate::ui::{Confirmation, errors::UserText};

pub fn choose_wav<S: TranscriptionHost>(_: &mut S, tx: &mut Tx) {
    tx.open_file(
        FileDialogOptions {
            title: "Scegli un WAV".into(),
            ..Default::default()
        }
        .filter("Audio WAV", &["wav"]),
        |state: &mut S, answer, _| {
            if state.transcription().busy() {
                return;
            }
            match answer {
                Ok(Some(path)) => select_wav(state, path),
                Ok(None) => {}
                Err(error) => state.fail(error),
            }
        },
    );
}

pub fn select_wav<S: TranscriptionHost>(state: &mut S, path: PathBuf) {
    let result = state.transcription_mut().select_wav(path);
    state.report(result);
}

pub fn select_run<S: TranscriptionHost>(state: &mut S, path: PathBuf) {
    let result = state.transcription_mut().select_run(path);
    state.report(result);
}

pub fn use_last_recording<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    if let Some(path) = state.last_recording().map(Path::to_path_buf) {
        select_wav(state, path);
    }
}

/// Shows the job's chunks instead of its text, or its text again.
pub fn show_chunks<S: TranscriptionHost>(state: &mut S, chunks: bool) {
    state.transcription_mut().show_chunks = chunks;
}

pub fn start<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    start_with(state, false);
}

fn start_with<S: TranscriptionHost>(state: &mut S, allow_model_download: bool) {
    let Some(request) = start_request(state, allow_model_download) else {
        return;
    };
    let screen = state.transcription_mut();
    match screen.asr.start(request) {
        Ok(StartOutcome::Started { run_state_path }) => job_started(screen, run_state_path),
        Ok(StartOutcome::Existing { run_state_path }) => {
            let refreshed = screen.refresh_runs();
            let selected = screen.select_run(run_state_path);
            state.report(selected.and(refreshed));
        }
        Err(error) => refused(state, error, |state, _| start_with(state, true)),
    }
}

/// Reports why a job did not start. A missing model asks first whether to
/// download it: then `retry` starts the job again, allowed to.
fn refused<S: TranscriptionHost>(
    state: &mut S,
    error: AppError,
    retry: impl FnOnce(&mut S, &mut Tx) + 'static,
) {
    if !model_handlers::ask_for_missing(state, &error, retry) {
        state.fail(error);
    }
}

/// A new run for the selected WAV, with the session's options or the saved ones.
fn start_request<S: TranscriptionHost>(
    state: &S,
    allow_model_download: bool,
) -> Option<StartTranscriptionRequest> {
    let screen = state.transcription();
    if screen.busy() {
        return None;
    }
    let (Some(wav), Some(defaults), Some(window)) =
        (screen.wav.clone(), screen.defaults(), state.handle())
    else {
        return None;
    };
    let (progress, download, chunk, finished) = callbacks(&window);
    Some(StartTranscriptionRequest {
        wav_path: wav,
        defaults,
        allow_model_download,
        on_started: None,
        on_progress: Some(progress),
        on_model_download: Some(download),
        on_event: Some(event_callback(&window)),
        on_chunk: Some(chunk),
        on_finished: Some(finished),
    })
}

pub fn request_restart<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    let screen = state.transcription();
    if screen.run_needs_recovery
        && let Some(path) = screen.run.clone()
    {
        state.ask(Confirmation::new(
            "Il checkpoint e gli eventuali risultati verranno conservati nella cartella \
             recovery. Qaptar avvierà una nuova trascrizione dallo stesso WAV.",
            "Archivia e trascrivi",
            move |state: &mut S, _| restart(state, path, false),
        ));
    }
}

fn restart<S: TranscriptionHost>(state: &mut S, path: PathBuf, allow_model_download: bool) {
    let screen = state.transcription();
    if !screen.run_needs_recovery || screen.run.as_ref() != Some(&path) {
        return;
    }
    let (Some(wav), Some(request)) = (
        screen.wav.clone(),
        start_request(state, allow_model_download),
    ) else {
        return;
    };
    let screen = state.transcription_mut();
    match screen.asr.restart(&path, request) {
        Ok(RestartOutcome::Intact) => select_run(state, path),
        Ok(RestartOutcome::Restarted { archive }) => {
            let selected = screen.select_wav(wav);
            let refreshed = screen.refresh_runs();
            job_started(screen, path);
            match selected.and(refreshed) {
                Ok(()) => state.say(format!("Checkpoint archiviato in {}.", archive.display())),
                Err(error) => state.fail(error),
            }
        }
        Err(error) => refused(state, error, move |state, _| restart(state, path, true)),
    }
}

pub fn resume<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    resume_with(state, false);
}

fn resume_with<S: TranscriptionHost>(state: &mut S, allow_model_download: bool) {
    let screen = state.transcription();
    if screen.busy() {
        return;
    }
    let (Some(path), Some(window)) = (screen.run.clone(), state.handle()) else {
        return;
    };
    let (progress, download, chunk, finished) = callbacks(&window);
    let result = state
        .transcription()
        .asr
        .resume(ResumeTranscriptionRequest {
            run_state_path: path.clone(),
            overrides: Default::default(),
            start_from_chunk: None,
            allow_model_download,
            on_started: None,
            on_progress: Some(progress),
            on_model_download: Some(download),
            on_event: Some(event_callback(&window)),
            on_chunk: Some(chunk),
            on_finished: Some(finished),
        });
    job_requested(state, result, path, |state, _| resume_with(state, true));
}

pub fn redo<S: TranscriptionHost>(state: &mut S, index: u32) {
    redo_with(state, index, false);
}

fn redo_with<S: TranscriptionHost>(state: &mut S, index: u32, allow_model_download: bool) {
    let screen = state.transcription();
    if screen.busy() {
        return;
    }
    let (Some(path), Some(window)) = (screen.run.clone(), state.handle()) else {
        return;
    };
    let (progress, download, chunk, finished) = callbacks(&window);
    let result = state
        .transcription()
        .asr
        .redo_chunk(RedoChunkTranscriptionRequest {
            run_state_path: path.clone(),
            chunk_index: index,
            overrides: Default::default(),
            allow_model_download,
            on_started: None,
            on_progress: Some(progress),
            on_model_download: Some(download),
            on_event: Some(event_callback(&window)),
            on_chunk: Some(chunk),
            on_finished: Some(finished),
        });
    job_requested(state, result, path, move |state, _| {
        redo_with(state, index, true)
    });
}

pub fn export_txt<S: TranscriptionHost>(state: &mut S, tx: &mut Tx) {
    let screen = state.transcription();
    let Some(text) = screen.transcript.clone() else {
        return;
    };
    let file_name = screen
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
        move |state: &mut S, answer, _| match answer {
            Ok(Some(path)) => state.report(std::fs::write(path, text)),
            Ok(None) => {}
            Err(error) => state.fail(error),
        },
    );
}

pub fn cancel<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    let result = state.transcription().asr.cancel();
    state.report(result);
}

pub fn copy<S: TranscriptionHost>(state: &mut S, tx: &mut Tx) {
    if let Some(text) = &state.transcription().transcript {
        tx.copy_then(text, |state: &mut S, result, _| match result {
            Ok(()) => state.say("Testo copiato."),
            Err(error) => state.fail(error),
        });
    }
}

pub fn open_txt<S: TranscriptionHost>(state: &mut S, tx: &mut Tx) {
    if let Some(path) = &state.transcription().run {
        let result = tx.open_path(final_text_path(path));
        state.report(result);
    }
}

pub fn open_runs<S: TranscriptionHost>(state: &mut S, tx: &mut Tx) {
    match state.transcription().asr.prepare_runs_dir() {
        Ok(dir) => {
            let result = tx.open_path(dir);
            state.report(result);
        }
        Err(error) => state.fail(error),
    }
}

pub fn release_model<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    if state.transcription().busy() {
        return;
    }
    match state.transcription().asr.release_resources() {
        Ok(()) => state.say("Modello rilasciato dalla memoria."),
        Err(error) => state.fail(error),
    }
}

pub fn request_delete_run<S: TranscriptionHost>(state: &mut S, path: PathBuf) {
    state.ask(Confirmation::new(
        "Eliminare il checkpoint e il TXT di questo lavoro? Il WAV resta nella cartella di \
         registrazione.",
        "Elimina lavoro",
        move |state: &mut S, _| {
            let result = state.transcription().asr.delete_run(&path);
            removed(state, result.map(|()| "Lavoro eliminato.".into()));
        },
    ));
}

pub fn request_clean_runs<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    state.ask(Confirmation::new(
        format!(
            "Eliminare checkpoint e TXT dei lavori più vecchi e conservare gli ultimi \
             {KEEP_RECENT_RUNS}? I WAV restano nelle cartelle di registrazione."
        ),
        "Pulisci lavori",
        |state: &mut S, _| {
            let result = state.transcription().asr.clean_runs();
            removed(
                state,
                result.map(|count| format!("Lavori eliminati: {count}.")),
            );
        },
    ));
}

/// Reports a deletion, after updating the runs it changed.
fn removed<S: TranscriptionHost>(state: &mut S, outcome: AppResult<String>) {
    let refreshed = state.transcription_mut().refresh_after_removal();
    match (outcome, refreshed) {
        (Err(error), _) | (Ok(_), Err(error)) => state.fail(error),
        (Ok(message), Ok(())) => state.say(message),
    }
}

fn job_requested<S: TranscriptionHost>(
    state: &mut S,
    result: AppResult<()>,
    path: PathBuf,
    retry: impl FnOnce(&mut S, &mut Tx) + 'static,
) {
    match result {
        Ok(()) => {
            job_started(state.transcription_mut(), path);
            *state.message_mut() = None;
        }
        Err(error) => refused(state, error, retry),
    }
}

fn job_started(screen: &mut TranscriptionScreen, run_state_path: PathBuf) {
    screen.progress = Some(Progress::Preparing);
    screen.run = Some(run_state_path);
}

fn job_finished<S: TranscriptionHost>(state: &mut S, result: TranscriptionState, path: PathBuf) {
    let message = match result {
        TranscriptionState::Cancelled { .. } => {
            Some("Trascrizione interrotta. Puoi riprendere dal checkpoint.".to_string())
        }
        TranscriptionState::Error { error, .. } => Some(error.as_ref().user_text()),
        _ => None,
    };
    let screen = state.transcription_mut();
    screen.progress = None;
    let refreshed = screen.refresh_runs();
    let selected = if screen.asr.run_exists(&path) {
        Some(screen.select_run(path))
    } else {
        screen.run = None;
        screen.run_needs_recovery = false;
        screen.chunks.clear();
        None
    };
    if let Err(error) = refreshed {
        state.fail(error);
    }
    if let Some(selected) = selected {
        state.report(selected);
    }
    if let Some(message) = message {
        state.say(message);
    }
}

fn callbacks<S: TranscriptionHost>(
    window: &AppHandle<S>,
) -> (
    OnTranscriptionProgress,
    OnModelProgress,
    OnTranscriptionChunk,
    OnTranscriptionFinished,
) {
    let handle = window.clone();
    let progress = Arc::new(move |progress: TranscriptionProgress| {
        handle.update(move |state: &mut S, _| {
            let screen = state.transcription_mut();
            if screen.transcribing() {
                screen.progress = Some(Progress::Chunks(progress));
            }
        });
    });
    let handle = window.clone();
    let download = Arc::new(move |progress: ModelProgress| {
        handle.update(move |state: &mut S, _| {
            let screen = state.transcription_mut();
            if screen.transcribing() {
                screen.progress = Some(Progress::Download(progress));
            }
        });
    });
    let handle = window.clone();
    let chunk = Arc::new(move |index, status, text, error| {
        handle.update(move |state: &mut S, _| {
            let screen = state.transcription_mut();
            if screen.transcribing() {
                screen.chunks.insert(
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
        handle.update(move |state: &mut S, _| job_finished(state, result, path));
    });
    (progress, download, chunk, finished)
}

fn event_callback<S: TranscriptionHost>(window: &AppHandle<S>) -> OnTranscriptionEvent {
    let handle = window.clone();
    Arc::new(move |event| {
        handle.update(move |state: &mut S, _| {
            state.transcription().asr.append_log_entry(
                event.level(),
                messages::event_text(&event),
                messages::event_path(&event),
            );
        });
    })
}
