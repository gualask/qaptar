use serde::Deserialize;

use super::run_state_path;

#[derive(Debug, Clone, Deserialize)]
pub struct TranscriptionComputeRunStatePathArgs {
    pub wav_path: String,
}

#[tauri::command]
pub fn transcription_compute_run_state_path(
    app: tauri::AppHandle,
    args: TranscriptionComputeRunStatePathArgs,
) -> std::result::Result<String, String> {
    let wav_path = std::path::PathBuf::from(args.wav_path);
    let run_state_path = run_state_path::compute_run_state_path(&app, &wav_path)?;
    Ok(run_state_path.display().to_string())
}
