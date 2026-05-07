use crate::features::transcription::TranscriptionService;
use crate::interface::ui::events::{emit_transcription_logs_snapshot, emit_transcription_state};

#[tauri::command]
pub fn transcription_subscribe_state(
    app: tauri::AppHandle,
    service: tauri::State<'_, TranscriptionService>,
) {
    emit_transcription_state(&app, service.state());
}

#[tauri::command]
pub fn transcription_subscribe_logs(
    app: tauri::AppHandle,
    service: tauri::State<'_, TranscriptionService>,
) {
    emit_transcription_logs_snapshot(&app, service.logs());
}
