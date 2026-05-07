pub mod domain;
pub mod features;
pub mod infrastructure;
mod shared;

mod interface;

use tauri::Manager;

use crate::features::recording::RecordingService;
use crate::interface::commands::app::{app_get_platform, app_quit, app_resolve_output_dir};
use crate::interface::commands::recording::{
    recording_clear_logs, recording_get_logs, recording_get_state, recording_reset,
    recording_set_debug_log_enabled, recording_set_gains_db, recording_set_meter_enabled,
    recording_start, recording_stop, recording_subscribe_logs, recording_subscribe_state,
};
use crate::interface::commands::settings::{
    settings_get, settings_reset, settings_set_capture_mode, settings_set_gains_db,
    settings_set_mic_mode, settings_set_output_dir, settings_set_profile,
    settings_set_render_device_id, settings_set_transcription_defaults,
};
use crate::interface::commands::system::system_get_hardware_capabilities;
use crate::interface::commands::transcription::{
    transcription_cancel, transcription_clean_old_runs, transcription_clear_logs,
    transcription_compute_run_state_path, transcription_delete_run, transcription_get_logs,
    transcription_get_run_chunks, transcription_get_runs_dir, transcription_get_state,
    transcription_list_runs, transcription_list_supported_models, transcription_redo_chunk,
    transcription_release_resources, transcription_resolve_parakeet_choice, transcription_resume,
    transcription_start, transcription_subscribe_logs, transcription_subscribe_state,
};
use crate::interface::commands::wav::wav_repair_in_place;
use crate::interface::commands::windows::{
    windows_list_active_audio_session_pids, windows_list_processes, windows_list_render_devices,
};
use crate::shared::settings_service::SettingsService;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (
        recording_service,
        system_query_service,
        diagnostics_service,
        wav_tools_service,
        transcription_service,
    ) = crate::interface::wiring::build_app_services();

    tauri::Builder::default()
        .manage(recording_service)
        .manage(system_query_service)
        .manage(diagnostics_service)
        .manage(wav_tools_service)
        .manage(transcription_service)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            app_get_platform,
            app_quit,
            app_resolve_output_dir,
            settings_get,
            settings_reset,
            settings_set_profile,
            settings_set_gains_db,
            settings_set_render_device_id,
            settings_set_output_dir,
            settings_set_capture_mode,
            settings_set_mic_mode,
            settings_set_transcription_defaults,
            windows_list_processes,
            windows_list_active_audio_session_pids,
            windows_list_render_devices,
            recording_get_state,
            recording_get_logs,
            recording_subscribe_state,
            recording_subscribe_logs,
            recording_set_meter_enabled,
            recording_set_gains_db,
            recording_set_debug_log_enabled,
            recording_clear_logs,
            recording_reset,
            recording_start,
            recording_stop,
            transcription_get_state,
            transcription_get_logs,
            transcription_subscribe_state,
            transcription_subscribe_logs,
            transcription_clear_logs,
            transcription_compute_run_state_path,
            transcription_get_run_chunks,
            transcription_list_runs,
            transcription_clean_old_runs,
            transcription_delete_run,
            transcription_start,
            transcription_resume,
            transcription_redo_chunk,
            transcription_cancel,
            transcription_get_runs_dir,
            transcription_list_supported_models,
            transcription_release_resources,
            transcription_resolve_parakeet_choice,
            system_get_hardware_capabilities,
            wav_repair_in_place
        ])
        .setup(|app| {
            // Enforce a minimum window size (and default size) at runtime.
            // This is more reliable than only relying on config for some platforms/webviews.
            if let Some(window) = app.get_webview_window("main") {
                let size = tauri::Size::Logical(tauri::LogicalSize::new(1100.0, 720.0));
                let _ = window.set_min_size(Some(size));
                let _ = window.set_size(size);
                let _ = window.center();
            }

            crate::interface::ui::tray::build_tray(app.handle())?;
            let config_dir = app
                .path()
                .app_config_dir()
                .map_err(|e| format!("app_config_dir failed: {e:?}"))?;
            let settings =
                SettingsService::load_or_default(config_dir.clone()).map_err(|e| e.to_string())?;

            // Persistent crash logs (panic hook). Written to config dir and (if configured) to the
            // user-selected output directory for easier access.
            crate::shared::diagnostic::crash_log::init_crash_logging(
                config_dir.clone(),
                settings.get_output_dir().clone(),
            );

            // Apply persisted gains to the live recording service so sliders work immediately.
            let (render_gain_db, mic_gain_db) = settings.get_gains_db();
            app.state::<RecordingService>()
                .set_gains_db(render_gain_db, mic_gain_db);

            app.manage(settings);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
