use crate::features::recording::RecordingService;

#[tauri::command]
pub fn recording_clear_logs(
    service: tauri::State<'_, RecordingService>,
) -> std::result::Result<(), String> {
    service.clear_logs();
    Ok(())
}
