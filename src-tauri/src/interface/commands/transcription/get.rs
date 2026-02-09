use crate::features::transcription::TranscriptionService;

#[tauri::command]
pub fn transcription_get_state(
    service: tauri::State<'_, TranscriptionService>,
) -> std::result::Result<crate::features::transcription::TranscriptionState, String> {
    Ok(service.state())
}
