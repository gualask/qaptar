use std::path::{Path, PathBuf};

use crate::shared::kernel::error::{AppError, AppResult};

pub(super) fn transcription_runs_dir(config_dir: &Path) -> PathBuf {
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

#[cfg(test)]
mod tests {
    use super::*;

    // Pinned from the code that wrote existing checkpoints: a different hash
    // would orphan every run already on disk.
    fn checkpoint_hash(wav_path: &str) -> String {
        blake3::hash(normalized_path_id(Path::new(wav_path)).as_bytes())
            .to_hex()
            .to_string()
    }

    #[cfg(windows)]
    #[test]
    fn windows_path_id_folds_case_and_separators() {
        let wav = "C:\\Users\\Andrea\\Registrazioni\\Riunione Lunedì.WAV";
        assert_eq!(
            normalized_path_id(Path::new(wav)),
            "c:/users/andrea/registrazioni/riunione lunedì.wav"
        );
        assert_eq!(
            checkpoint_hash(wav),
            "56517567446a2283d57b5ad601c53997984478edfa08e4e45d1af1774637ca06"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn unix_path_id_keeps_case_and_folds_separators() {
        let wav = "/Users/andrea/Registrazioni/Riunione Lunedì.wav";
        assert_eq!(normalized_path_id(Path::new(wav)), wav);
        assert_eq!(
            checkpoint_hash(wav),
            "f94ff9e9371c9278e0a81cc7c8dae8b2050910df66bf1d11f51e7edbac3e1908"
        );
        assert_eq!(
            checkpoint_hash("C:\\Users\\Andrea\\Registrazioni\\Riunione Lunedì.WAV"),
            "7cd4b149da6d6aba082da3b3c878d1eeb2016e81084b229e55fa7b647fec18e9"
        );
    }

    #[test]
    fn run_state_file_is_named_after_stem_and_hash() {
        let dir = std::env::temp_dir().join(format!(
            "qaptar-run-path-{}-{}",
            std::process::id(),
            crate::shared::kernel::logging::now_ms()
        ));
        std::fs::create_dir(&dir).unwrap();
        let wav = dir.join("Riunione.wav");
        std::fs::write(&wav, b"").unwrap();

        let config = Path::new("profile");
        let path = compute_run_state_path(config, &wav).unwrap();
        let canonical = std::fs::canonicalize(&wav).unwrap();
        let hash = checkpoint_hash(canonical.to_str().unwrap());

        assert_eq!(
            path,
            config
                .join("transcriptions")
                .join(format!("Riunione.{hash}.json"))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
