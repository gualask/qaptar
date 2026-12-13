//! What a running job reports, applied to the screen on the window's thread.

use std::path::PathBuf;
use std::sync::Arc;

use qaptar_core::shared::kernel::logging::AppLogStore;
use qaptar_core::transcription::{
    ModelProgress, TranscriptionCallbacks, TranscriptionProgress, TranscriptionState,
    domain::{ChunkStatus, TranscriptionEvent},
};
use rune::AppHandle;

use super::{ChunkPreview, Progress, RunStage, TranscriptionHost, messages};
use crate::ui::errors::UserText;

pub(super) fn callbacks<S: TranscriptionHost>(window: &AppHandle<S>) -> TranscriptionCallbacks {
    let chunk = on_window(window, chunk_done);
    let finished = on_window(window, job_finished);
    TranscriptionCallbacks {
        on_progress: Some(on_window(window, progressed)),
        on_model_download: Some(on_window(window, downloading)),
        on_event: Some(on_window(window, log_event)),
        on_chunk: Some(Arc::new(move |index, status, text| {
            chunk((index, status, text))
        })),
        on_finished: Some(Arc::new(move |result, path| finished((result, path)))),
    }
}

/// Hands each report of the job to `apply`, on the window's thread.
fn on_window<S: TranscriptionHost, T: Send + 'static>(
    window: &AppHandle<S>,
    apply: fn(&mut S, T),
) -> Arc<dyn Fn(T) + Send + Sync> {
    let window = window.clone();
    Arc::new(move |report| {
        window.update(move |state: &mut S, _| apply(state, report));
    })
}

fn progressed<S: TranscriptionHost>(state: &mut S, progress: TranscriptionProgress) {
    let screen = state.transcription_mut();
    if !screen.transcribing() {
        return;
    }
    screen.progress = Some(Progress::Chunks(progress));
    if let Err(error) = screen.list_running_run() {
        state.fail(error);
    }
}

fn downloading<S: TranscriptionHost>(state: &mut S, progress: ModelProgress) {
    let screen = state.transcription_mut();
    if screen.transcribing() {
        screen.progress = Some(Progress::Download(progress));
    }
}

fn chunk_done<S: TranscriptionHost>(
    state: &mut S,
    (index, status, text): (u32, ChunkStatus, String),
) {
    let screen = state.transcription_mut();
    if screen.transcribing() {
        screen.chunks.insert(index, ChunkPreview { status, text });
    }
}

fn log_event<S: TranscriptionHost>(state: &mut S, event: TranscriptionEvent) {
    state.transcription().asr.append_log_entry(
        event.level(),
        messages::event_text(&event),
        messages::event_path(&event),
    );
}

/// Shows what the WAV is left with, which may be the run it had before.
fn job_finished<S: TranscriptionHost>(
    state: &mut S,
    (result, path): (TranscriptionState, PathBuf),
) {
    let screen = state.transcription_mut();
    screen.progress = None;
    let refreshed = screen.refresh_runs();
    let selected = if screen.asr.run_exists(&path) {
        screen.select_run(path)
    } else {
        screen.clear_run();
        Ok(())
    };
    let message = finish_message(&result, screen.run_stage());
    state.report(selected.and(refreshed));
    if let Some(message) = message {
        state.say(message);
    }
}

/// What the user is told when a job ends without its text: stopped, with
/// `left` as the stage of the run the WAV has then, or failed.
fn finish_message(result: &TranscriptionState, left: Option<RunStage>) -> Option<String> {
    match result {
        TranscriptionState::Cancelled { .. } => Some(messages::stopped_text(left).into()),
        TranscriptionState::Error { error, .. } => Some(error.as_ref().user_text()),
        _ => None,
    }
}
