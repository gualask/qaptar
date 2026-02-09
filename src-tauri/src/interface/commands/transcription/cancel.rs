use crate::features::transcription::TranscriptionService;
use crate::interface::ui::events::emit_transcription_state;
use crate::shared::logging::LogLevel;

use super::super::ui_log::append_and_emit_log;

#[tauri::command]
pub fn transcription_cancel(
    app: tauri::AppHandle,
    service: tauri::State<'_, TranscriptionService>,
) -> std::result::Result<(), String> {
    service.cancel().map_err(|e| e.to_string())?;
    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_transcription_log_entry,
        "transcription",
        LogLevel::Info,
        "Cancel requested",
        None,
    );
    emit_transcription_state(&app, service.state());
    Ok(())
}
