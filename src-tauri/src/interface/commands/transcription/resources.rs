use tauri::Manager;

use crate::features::transcription::TranscriptionService;

#[tauri::command]
pub fn transcription_get_runs_dir(app: tauri::AppHandle) -> std::result::Result<String, String> {
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("app_config_dir failed: {e:?}"))?;
    Ok(config_dir.join("transcriptions").display().to_string())
}

#[tauri::command]
pub fn transcription_release_resources(
    service: tauri::State<'_, TranscriptionService>,
) -> std::result::Result<(), String> {
    service.release_resources().map_err(|e| e.to_string())
}
