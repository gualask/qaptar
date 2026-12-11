//! What a running job reports, applied to the screen from the UI thread.

use std::path::PathBuf;
use std::sync::Arc;

use qaptar_core::shared::kernel::logging::AppLogStore;
use qaptar_core::transcription::{
    ModelProgress, OnModelProgress, OnTranscriptionChunk, OnTranscriptionEvent,
    OnTranscriptionFinished, OnTranscriptionProgress, TranscriptionProgress, TranscriptionState,
};
use rune::AppHandle;

use super::{ChunkPreview, Progress, TranscriptionHost, messages};
use crate::ui::errors::UserText;

fn job_finished<S: TranscriptionHost>(state: &mut S, result: TranscriptionState, path: PathBuf) {
    let message = finish_message(&result);
    let screen = state.transcription_mut();
    screen.progress = None;
    let refreshed = screen.refresh_runs();
    let selected = if screen.asr.run_exists(&path) {
        Some(screen.select_run(path))
    } else {
        screen.clear_run();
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

/// What the user is told when a job ends without its text: stopped or
/// failed.
fn finish_message(result: &TranscriptionState) -> Option<String> {
    match result {
        TranscriptionState::Cancelled { .. } => {
            Some("Trascrizione interrotta. Puoi riprendere dal checkpoint.".to_string())
        }
        TranscriptionState::Error { error, .. } => Some(error.as_ref().user_text()),
        _ => None,
    }
}

pub(super) fn callbacks<S: TranscriptionHost>(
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
    let chunk = Arc::new(move |index, status, text| {
        handle.update(move |state: &mut S, _| {
            let screen = state.transcription_mut();
            if screen.transcribing() {
                screen.chunks.insert(index, ChunkPreview { status, text });
            }
        });
    });
    let handle = window.clone();
    let finished = Arc::new(move |result, path: PathBuf| {
        handle.update(move |state: &mut S, _| job_finished(state, result, path));
    });
    (progress, download, chunk, finished)
}

pub(super) fn event_callback<S: TranscriptionHost>(window: &AppHandle<S>) -> OnTranscriptionEvent {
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
