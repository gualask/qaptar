use crate::features::recording::{LogEntry, LogLevel, RecordingService};

use super::super::ui_log::append_and_emit_log;

#[tauri::command]
pub fn recording_get_logs(service: tauri::State<'_, RecordingService>) -> Vec<LogEntry> {
    service.logs()
}

#[tauri::command]
pub fn recording_clear_logs(
    app: tauri::AppHandle,
    service: tauri::State<'_, RecordingService>,
) -> std::result::Result<(), String> {
    service.clear_logs();
    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_log_entry,
        "recording",
        LogLevel::Info,
        "Logs cleared",
        None,
    );
    Ok(())
}
