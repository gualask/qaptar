use tauri::Manager;

use super::super::ui_log::append_and_emit_log;
use crate::features::transcription::{
    OnModelDownloadProgress, OnTranscriptionChunk, OnTranscriptionFinished, OnTranscriptionLog,
    OnTranscriptionProgress, OnTranscriptionStarted, TranscriptionService, TranscriptionState,
};
use crate::interface::ui::events::{
    emit_transcription_chunk, emit_transcription_model_download, emit_transcription_progress,
    emit_transcription_state, TranscriptionChunkEvent,
};

pub struct TranscriptionCommandCallbacks {
    pub on_started: OnTranscriptionStarted,
    pub on_progress: OnTranscriptionProgress,
    pub on_model_download: OnModelDownloadProgress,
    pub on_log: OnTranscriptionLog,
    pub on_chunk: OnTranscriptionChunk,
    pub on_finished: OnTranscriptionFinished,
}

pub fn make_transcription_command_callbacks(
    app: tauri::AppHandle,
) -> TranscriptionCommandCallbacks {
    let app_for_started = app.clone();
    let on_started: OnTranscriptionStarted = std::sync::Arc::new(move |path| {
        if crate::shared::diagnostic::debug_log::is_enabled() {
            crate::shared::diagnostic::debug_log::start_session_for_wav(path.clone());
        }
        let service = app_for_started.state::<TranscriptionService>();
        emit_transcription_state(&app_for_started, service.state());
    });

    let app_for_progress = app.clone();
    let on_progress: OnTranscriptionProgress = std::sync::Arc::new(move |p| {
        emit_transcription_progress(&app_for_progress, p);
    });

    let app_for_download = app.clone();
    let on_model_download: OnModelDownloadProgress = std::sync::Arc::new(move |p| {
        emit_transcription_model_download(&app_for_download, p);
    });

    let app_for_log = app.clone();
    let on_log: OnTranscriptionLog = std::sync::Arc::new(move |level, message, path| {
        let service = app_for_log.state::<TranscriptionService>();
        let _ = append_and_emit_log(
            &app_for_log,
            &*service,
            crate::interface::ui::events::emit_transcription_log_entry,
            "transcription",
            level,
            message,
            path,
        );
    });

    let app_for_chunk = app.clone();
    let on_chunk: OnTranscriptionChunk =
        std::sync::Arc::new(move |chunk_index, status, text, error| {
            let status_s = match status {
                crate::features::transcription::domain::ChunkStatus::Pending => "pending",
                crate::features::transcription::domain::ChunkStatus::Done => "done",
                crate::features::transcription::domain::ChunkStatus::Error => "error",
            }
            .to_string();
            emit_transcription_chunk(
                &app_for_chunk,
                TranscriptionChunkEvent {
                    chunk_index,
                    status: status_s,
                    text,
                    error,
                },
            );
        });

    let app_for_finished = app.clone();
    let on_finished: OnTranscriptionFinished = std::sync::Arc::new(move |state, _path| {
        if crate::shared::diagnostic::debug_log::is_enabled() {
            crate::shared::diagnostic::debug_log::stop_session();
        }
        if let TranscriptionState::Error { message, .. } = &state {
            eprintln!("Transcription error: {message}");
        }
        let service = app_for_finished.state::<TranscriptionService>();
        emit_transcription_state(&app_for_finished, service.state());
    });

    TranscriptionCommandCallbacks {
        on_started,
        on_progress,
        on_model_download,
        on_log,
        on_chunk,
        on_finished,
    }
}
