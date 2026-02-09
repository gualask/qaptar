use super::ui_log::append_and_emit_log;
use crate::features::recording::{LogLevel, RecordingService};
use crate::features::recording::WavToolsService;

#[tauri::command]
pub fn wav_repair_in_place(
    app: tauri::AppHandle,
    wav_tools: tauri::State<'_, WavToolsService>,
    service: tauri::State<'_, RecordingService>,
    path: std::path::PathBuf,
) -> std::result::Result<(), String> {
    match wav_tools.repair_in_place(&path) {
        Ok(()) => {
            append_and_emit_log(
                &app,
                &*service,
                crate::interface::ui::events::emit_log_entry,
                "recording",
                LogLevel::Info,
                "WAV repaired",
                Some(path.display().to_string()),
            );
            Ok(())
        }
        Err(e) => {
            let message = e.to_string();
            append_and_emit_log(
                &app,
                &*service,
                crate::interface::ui::events::emit_log_entry,
                "recording",
                LogLevel::Error,
                message.clone(),
                Some(path.display().to_string()),
            );
            Err(message)
        }
    }
}
