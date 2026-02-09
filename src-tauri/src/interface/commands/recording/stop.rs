use crate::features::recording::{LogLevel, RecordingService};

use super::super::ui_log::append_and_emit_log;

#[tauri::command]
pub fn recording_stop(
    app: tauri::AppHandle,
    service: tauri::State<'_, RecordingService>,
) -> std::result::Result<(), String> {
    service.stop().map_err(|e| e.to_string())?;
    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_log_entry,
        "recording",
        LogLevel::Info,
        "Stop requested",
        None,
    );
    Ok(())
}
