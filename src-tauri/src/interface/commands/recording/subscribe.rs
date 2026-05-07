use crate::features::recording::RecordingService;
use crate::interface::ui::events::{emit_recording_logs_snapshot, emit_recording_state};

#[tauri::command]
pub fn recording_subscribe_state(
    app: tauri::AppHandle,
    service: tauri::State<'_, RecordingService>,
) {
    emit_recording_state(&app, service.state());
}

#[tauri::command]
pub fn recording_subscribe_logs(
    app: tauri::AppHandle,
    service: tauri::State<'_, RecordingService>,
) {
    emit_recording_logs_snapshot(&app, service.logs());
}
