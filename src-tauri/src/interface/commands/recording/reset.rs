use crate::features::recording::RecordingService;
use crate::interface::ui::events::{emit_recording_logs_snapshot, emit_recording_state};

use super::super::ui_log::emit_log_entry;

#[tauri::command]
pub fn recording_reset(
    app: tauri::AppHandle,
    service: tauri::State<'_, RecordingService>,
) -> std::result::Result<(), String> {
    let entry = service.reset().map_err(|e| e.to_string())?;
    crate::shared::diagnostic::debug_log::stop_session();
    emit_log_entry(
        &app,
        crate::interface::ui::events::emit_log_entry,
        "recording",
        entry,
    );
    emit_recording_state(&app, service.state());
    emit_recording_logs_snapshot(&app, service.logs());
    Ok(())
}
