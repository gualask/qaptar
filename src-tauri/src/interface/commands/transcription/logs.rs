use crate::features::transcription::TranscriptionService;
use crate::shared::logging::LogEntry;

#[tauri::command]
pub fn transcription_get_logs(service: tauri::State<'_, TranscriptionService>) -> Vec<LogEntry> {
    service.logs()
}

#[tauri::command]
pub fn transcription_clear_logs(
    service: tauri::State<'_, TranscriptionService>,
) -> std::result::Result<(), String> {
    service.clear_logs();
    Ok(())
}
