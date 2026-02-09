use serde::Deserialize;

use crate::features::transcription::{
    domain::TranscriptionOptionsPatch, RedoChunkTranscriptionRequest, TranscriptionService,
};
use crate::interface::ui::events::emit_transcription_state;
use crate::shared::logging::LogLevel;

use super::super::ui_log::append_and_emit_log;
use super::callbacks::make_transcription_command_callbacks;

#[derive(Debug, Clone, Deserialize)]
pub struct TranscriptionRedoChunkArgs {
    pub run_state_path: String,
    pub chunk_index: u32,
    #[serde(default)]
    pub overrides: TranscriptionOptionsPatch,
}

#[tauri::command]
pub fn transcription_redo_chunk(
    app: tauri::AppHandle,
    service: tauri::State<'_, TranscriptionService>,
    args: TranscriptionRedoChunkArgs,
) -> std::result::Result<(), String> {
    let run_state_path = std::path::PathBuf::from(args.run_state_path);

    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_transcription_log_entry,
        "transcription",
        LogLevel::Info,
        format!("Redo chunk requested: {}", args.chunk_index),
        Some(run_state_path.display().to_string()),
    );

    let callbacks = make_transcription_command_callbacks(app.clone());

    service
        .redo_chunk(RedoChunkTranscriptionRequest {
            run_state_path,
            chunk_index: args.chunk_index,
            overrides: args.overrides,
            on_started: Some(callbacks.on_started),
            on_progress: Some(callbacks.on_progress),
            on_model_download: Some(callbacks.on_model_download),
            on_log: Some(callbacks.on_log),
            on_chunk: Some(callbacks.on_chunk),
            on_finished: Some(callbacks.on_finished),
        })
        .map_err(|e| e.to_string())?;

    emit_transcription_state(&app, service.state());
    Ok(())
}
