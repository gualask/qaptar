use super::common::parse_profile;
use crate::shared::settings_service::{AppSettings, SettingsService};
use serde::Deserialize;

#[tauri::command]
pub fn settings_get(service: tauri::State<'_, SettingsService>) -> AppSettings {
    service.get()
}

#[tauri::command]
pub fn settings_reset(
    service: tauri::State<'_, SettingsService>,
    recording: tauri::State<'_, crate::features::recording::RecordingService>,
) -> std::result::Result<AppSettings, String> {
    let settings = service.reset_to_defaults().map_err(|e| e.to_string())?;
    recording.set_gains_db(settings.render_gain_db, settings.mic_gain_db);
    Ok(settings)
}

#[tauri::command]
pub fn settings_set_profile(
    service: tauri::State<'_, SettingsService>,
    profile: &str,
) -> std::result::Result<(), String> {
    let profile = parse_profile(profile)?;
    service.set_profile(profile).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn settings_set_output_dir(
    service: tauri::State<'_, SettingsService>,
    output_dir: Option<String>,
) -> std::result::Result<(), String> {
    let output_dir = crate::shared::paths::normalize_optional_output_dir(output_dir)
        .map_err(|e| e.to_string())?;
    service
        .set_output_dir(output_dir)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn settings_set_capture_mode(
    service: tauri::State<'_, SettingsService>,
    mode: crate::domain::CaptureMode,
) -> std::result::Result<(), String> {
    service.set_capture_mode(mode).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn settings_set_mic_mode(
    service: tauri::State<'_, SettingsService>,
    mic_mode: crate::domain::MicMode,
) -> std::result::Result<(), String> {
    service.set_mic_mode(mic_mode).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn settings_set_gains_db(
    settings: tauri::State<'_, SettingsService>,
    render_gain_db: f32,
    mic_gain_db: f32,
) -> std::result::Result<(), String> {
    settings
        .set_gains_db(render_gain_db, mic_gain_db)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn settings_set_render_device_id(
    settings: tauri::State<'_, SettingsService>,
    render_device_id: Option<String>,
) -> std::result::Result<(), String> {
    settings
        .set_render_device_id(render_device_id)
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Deserialize)]
pub struct SettingsSetTranscriptionDefaultsArgs {
    pub model_repo_id: String,
    pub model_revision: Option<String>,
    pub language: Option<String>,
    pub return_timestamps: bool,
}

#[tauri::command]
pub fn settings_set_transcription_defaults(
    settings: tauri::State<'_, SettingsService>,
    args: SettingsSetTranscriptionDefaultsArgs,
) -> std::result::Result<(), String> {
    settings
        .set_transcription_defaults(
            args.model_repo_id,
            args.model_revision,
            args.language,
            args.return_timestamps,
        )
        .map_err(|e| e.to_string())
}
