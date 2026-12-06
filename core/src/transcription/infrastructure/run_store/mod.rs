mod path;
mod runs;

use std::path::{Path, PathBuf};

pub(super) use crate::shared::fs::tmp_sibling_path;
use crate::shared::fs::write_atomic;
use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::RunStorePort;
use crate::transcription::domain::{
    RUN_STATE_SCHEMA_VERSION, RunError, TranscriptionRunListItem, TranscriptionRunState,
};

use path::{compute_run_state_path, transcription_runs_dir};
use runs::{archive_run_files, clean_old_runs_in_dir, delete_run_files, list_runs_in_dir};

/// Checkpoints as JSON files in the profile's runs folder, written atomically.
pub struct FsRunStore {
    config_dir: Option<PathBuf>,
}

impl FsRunStore {
    /// Without a profile folder every run operation fails.
    pub fn new(config_dir: Option<PathBuf>) -> Self {
        Self { config_dir }
    }

    fn config_dir(&self) -> AppResult<&Path> {
        self.config_dir
            .as_deref()
            .ok_or_else(|| AppError::from_rule(RunError::NoProfile))
    }

    fn runs_dir(&self) -> AppResult<PathBuf> {
        self.config_dir().map(transcription_runs_dir)
    }
}

impl RunStorePort for FsRunStore {
    fn run_state_path(&self, wav_path: &Path) -> AppResult<PathBuf> {
        compute_run_state_path(self.config_dir()?, wav_path)
    }

    fn prepare_runs_dir(&self) -> AppResult<PathBuf> {
        let dir = self.runs_dir()?;
        std::fs::create_dir_all(&dir).map_err(|e| AppError::io_path("create runs dir", &dir, e))?;
        Ok(dir)
    }

    fn owns(&self, run_state_path: &Path) -> bool {
        self.runs_dir()
            .is_ok_and(|dir| run_state_path.parent() == Some(dir.as_path()))
            && run_state_path.extension().and_then(|e| e.to_str()) == Some("json")
    }

    fn exists(&self, run_state_path: &Path) -> bool {
        run_state_path.is_file()
    }

    fn load(&self, run_state_path: &Path) -> AppResult<TranscriptionRunState> {
        load_run_state(run_state_path)
    }

    fn save(&self, run_state_path: &Path, state: &TranscriptionRunState) -> AppResult<()> {
        save_run_state_atomic(run_state_path, state)
    }

    fn read_final_text(&self, final_txt_path: &Path) -> AppResult<Option<String>> {
        match std::fs::read_to_string(final_txt_path) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AppError::io_path("read final txt", final_txt_path, e)),
        }
    }

    fn write_final_text(&self, final_txt_path: &Path, text: &str) -> AppResult<()> {
        std::fs::create_dir_all(final_txt_path.parent().unwrap_or_else(|| Path::new(".")))
            .map_err(|e| AppError::io_path("create final dir", final_txt_path, e))?;
        write_atomic(final_txt_path, text.as_bytes())
            .map_err(|e| AppError::io_path("write final txt", final_txt_path, e))
    }

    fn list(&self, limit: u32) -> AppResult<Vec<TranscriptionRunListItem>> {
        list_runs_in_dir(&self.runs_dir()?, limit)
    }

    fn archive(&self, run_state_path: &Path) -> AppResult<PathBuf> {
        archive_run_files(run_state_path)
    }

    fn delete(&self, run_state_path: &Path) -> AppResult<()> {
        delete_run_files(run_state_path)
    }

    fn delete_all_but_newest(&self, keep: u32) -> AppResult<u32> {
        clean_old_runs_in_dir(&self.runs_dir()?, keep)
    }
}

fn load_run_state(path: &Path) -> AppResult<TranscriptionRunState> {
    let s =
        std::fs::read_to_string(path).map_err(|e| AppError::io_path("read run state", path, e))?;
    let state: TranscriptionRunState = serde_json::from_str(&s)
        .map_err(|e| AppError::from_rule(RunError::CheckpointInvalid(e.to_string())))?;
    if state.schema_version != RUN_STATE_SCHEMA_VERSION {
        return Err(AppError::from_rule(RunError::CheckpointVersion(
            state.schema_version,
        )));
    }
    Ok(state)
}

fn save_run_state_atomic(path: &Path, state: &TranscriptionRunState) -> AppResult<()> {
    let dir = path
        .parent()
        .ok_or_else(|| AppError::invalid_input("invalid run_state_path"))?;
    std::fs::create_dir_all(dir).map_err(|e| AppError::io_path("create run state dir", dir, e))?;

    let data = serde_json::to_vec_pretty(state)
        .map_err(|e| AppError::invalid_input(format!("serialize run state failed: {e}")))?;
    write_atomic(path, &data).map_err(|e| AppError::io_path("write run state", path, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::domain::{
        ChunkStatus, TranscriptionModel, TranscriptionOptions, TranscriptionRunChunking,
        TranscriptionRunWavRef, new_run_state,
    };

    fn base_options() -> TranscriptionOptions {
        TranscriptionOptions {
            model: TranscriptionModel::Parakeet,
            ..TranscriptionOptions::default()
        }
    }

    #[test]
    fn save_and_load_run_state_roundtrip() {
        let dir = std::env::temp_dir().join("qaptar-run-state-tests");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("roundtrip.json");

        let wav = TranscriptionRunWavRef {
            path: "C:\\test.wav".to_string(),
            size_bytes: 123,
            modified_unix_ms: 456,
        };
        let chunking = TranscriptionRunChunking {
            sample_rate_hz: 16_000,
            chunk_len_s: 30.0,
            overlap_s: 3.0,
        };
        let state = new_run_state(wav, chunking, base_options(), vec![(0, 1600), (1000, 1600)]);

        save_run_state_atomic(&path, &state).unwrap();
        let loaded = load_run_state(&path).unwrap();

        assert_eq!(loaded.schema_version, state.schema_version);
        assert_eq!(loaded.wav.size_bytes, 123);
        assert_eq!(loaded.chunking.sample_rate_hz, 16_000);
        assert_eq!(loaded.chunks.len(), 2);
        assert_eq!(loaded.chunks[0].status, ChunkStatus::Pending);
        assert_eq!(loaded.base_options, base_options());
        assert_eq!(loaded.chunks[0].options_used, loaded.base_options);
    }
}
