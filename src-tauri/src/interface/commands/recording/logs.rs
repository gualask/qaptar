use crate::features::recording::{LogEntry, RecordingService};

#[tauri::command]
pub fn recording_get_logs(service: tauri::State<'_, RecordingService>) -> Vec<LogEntry> {
    service.logs()
}

#[tauri::command]
pub fn recording_clear_logs(
    service: tauri::State<'_, RecordingService>,
) -> std::result::Result<(), String> {
    service.clear_logs();
    Ok(())
}
