use crate::features::recording::{LogLevel, RecordingService};
use crate::interface::ui::events::emit_recording_state;
use tauri::Manager;

use super::super::ui_log::append_and_emit_log;

const STOP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(8);

#[tauri::command]
pub fn recording_stop(
    app: tauri::AppHandle,
    service: tauri::State<'_, RecordingService>,
) -> std::result::Result<(), String> {
    service.stop().map_err(|e| e.to_string())?;
    emit_recording_state(&app, service.state());
    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_log_entry,
        "recording",
        LogLevel::Info,
        "Stop requested",
        None,
    );
    if let Some(job_id) = service.active_stopping_job_id() {
        schedule_stop_timeout(app, job_id);
    }
    Ok(())
}

#[tauri::command]
pub fn recording_force_stop(
    app: tauri::AppHandle,
    service: tauri::State<'_, RecordingService>,
) -> std::result::Result<(), String> {
    let outcome = service.force_stop().map_err(|e| e.to_string())?;
    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_log_entry,
        "recording",
        LogLevel::Error,
        "Force stop requested",
        None,
    );
    append_force_stop_warning(&app, &service, outcome.warning);
    crate::shared::diagnostic::debug_log::stop_session();
    emit_recording_state(&app, outcome.state);
    Ok(())
}

fn schedule_stop_timeout(app: tauri::AppHandle, job_id: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(STOP_TIMEOUT);

        let service = app.state::<RecordingService>();
        let outcome = match service.force_stop_if_still_stopping(job_id) {
            Ok(Some(outcome)) => outcome,
            Ok(None) => return,
            Err(e) => {
                append_and_emit_log(
                    &app,
                    &*service,
                    crate::interface::ui::events::emit_log_entry,
                    "recording",
                    LogLevel::Error,
                    format!("Force stop failed: {e}"),
                    None,
                );
                return;
            }
        };

        append_and_emit_log(
            &app,
            &*service,
            crate::interface::ui::events::emit_log_entry,
            "recording",
            LogLevel::Error,
            "Recording stop timed out; force stop applied",
            None,
        );
        append_force_stop_warning(&app, &service, outcome.warning);
        crate::shared::diagnostic::debug_log::stop_session();
        emit_recording_state(&app, outcome.state);
    });
}

fn append_force_stop_warning(
    app: &tauri::AppHandle,
    service: &tauri::State<'_, RecordingService>,
    warning: Option<String>,
) {
    let Some(warning) = warning else {
        return;
    };

    append_and_emit_log(
        app,
        &**service,
        crate::interface::ui::events::emit_log_entry,
        "recording",
        LogLevel::Warn,
        warning,
        None,
    );
}
