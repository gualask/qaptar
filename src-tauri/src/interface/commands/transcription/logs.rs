use crate::features::transcription::TranscriptionService;
use crate::shared::logging::{LogEntry, LogLevel};

use super::super::ui_log::append_and_emit_log;

#[tauri::command]
pub fn transcription_get_logs(service: tauri::State<'_, TranscriptionService>) -> Vec<LogEntry> {
    service.logs()
}

#[tauri::command]
pub fn transcription_clear_logs(
    app: tauri::AppHandle,
    service: tauri::State<'_, TranscriptionService>,
) -> std::result::Result<(), String> {
    service.clear_logs();
    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_transcription_log_entry,
        "transcription",
        LogLevel::Info,
        "Logs cleared",
        None,
    );
    Ok(())
}
