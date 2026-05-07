use crate::features::transcription::TranscriptionService;

#[tauri::command]
pub fn transcription_clear_logs(
    service: tauri::State<'_, TranscriptionService>,
) -> std::result::Result<(), String> {
    service.clear_logs();
    Ok(())
}
