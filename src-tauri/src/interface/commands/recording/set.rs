use crate::features::recording::{LogLevel, RecordingService, RecordingState};

use super::super::ui_log::append_and_emit_log;

#[tauri::command]
pub fn recording_set_meter_enabled(
    service: tauri::State<'_, RecordingService>,
    enabled: bool,
) -> std::result::Result<(), String> {
    service.set_meter_enabled(enabled);
    Ok(())
}

#[tauri::command]
pub fn recording_set_gains_db(
    service: tauri::State<'_, RecordingService>,
    render_gain_db: f32,
    mic_gain_db: f32,
) -> std::result::Result<(), String> {
    service.set_gains_db(render_gain_db, mic_gain_db);
    Ok(())
}

#[tauri::command]
pub fn recording_set_debug_log_enabled(
    app: tauri::AppHandle,
    service: tauri::State<'_, RecordingService>,
    enabled: bool,
) -> std::result::Result<(), String> {
    crate::shared::diagnostic::debug_log::set_enabled(enabled);

    if enabled {
        match service.state() {
            RecordingState::Starting { path }
            | RecordingState::Recording { path, .. }
            | RecordingState::Stopping { path, .. } => {
                crate::shared::diagnostic::debug_log::start_session_for_wav(
                    std::path::PathBuf::from(path),
                );
            }
            _ => {}
        }
        append_and_emit_log(
            &app,
            &*service,
            crate::interface::ui::events::emit_log_entry,
            "recording",
            LogLevel::Info,
            "Debug log: enabled",
            None,
        );
    } else {
        crate::shared::diagnostic::debug_log::stop_session();
        append_and_emit_log(
            &app,
            &*service,
            crate::interface::ui::events::emit_log_entry,
            "recording",
            LogLevel::Info,
            "Debug log: disabled",
            None,
        );
    }

    Ok(())
}
