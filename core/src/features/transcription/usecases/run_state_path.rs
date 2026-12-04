use std::path::{Path, PathBuf};

use crate::shared::kernel::error::{AppError, AppResult};

pub fn transcription_runs_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("transcriptions")
}

pub fn compute_run_state_path(config_dir: &Path, wav_path: &Path) -> AppResult<PathBuf> {
    let canonical_wav =
        std::fs::canonicalize(wav_path).map_err(|e| AppError::io("canonicalize wav", e))?;
    let path_id = normalized_path_id(&canonical_wav);
    let hash = blake3::hash(path_id.as_bytes()).to_hex();
    let stem = canonical_wav
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("audio");
    Ok(transcription_runs_dir(config_dir).join(format!("{stem}.{hash}.json")))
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
