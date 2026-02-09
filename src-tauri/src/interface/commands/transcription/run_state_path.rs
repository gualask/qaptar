use std::path::{Path, PathBuf};

use tauri::Manager;

pub fn compute_run_state_path(
    app: &tauri::AppHandle,
    wav_path: &Path,
) -> Result<PathBuf, String> {
    let canonical_wav =
        std::fs::canonicalize(wav_path).map_err(|e| format!("canonicalize wav failed: {e}"))?;
    let path_id = normalized_path_id(&canonical_wav);
    let hash = blake3::hash(path_id.as_bytes()).to_hex().to_string();

    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("app_config_dir failed: {e:?}"))?;
    let runs_dir = config_dir.join("transcriptions");
    let stem = canonical_wav
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("audio");
    Ok(runs_dir.join(format!("{stem}.{hash}.json")))
}

fn normalized_path_id(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    #[cfg(windows)]
    {
        raw.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        raw
    }
}
