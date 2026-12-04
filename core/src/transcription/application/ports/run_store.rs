use std::path::{Path, PathBuf};

use crate::shared::kernel::error::AppResult;
use crate::transcription::domain::{TranscriptionRunListItem, TranscriptionRunState};

/// Where runs keep their checkpoint and final transcript.
pub trait RunStorePort: Send + Sync {
    /// The checkpoint a WAV's run uses; the same WAV always maps to the same file.
    fn run_state_path(&self, wav_path: &Path) -> AppResult<PathBuf>;
    /// The folder holding the runs, created if missing.
    fn prepare_runs_dir(&self) -> AppResult<PathBuf>;
    /// Whether `run_state_path` is a checkpoint inside the runs folder.
    fn owns(&self, run_state_path: &Path) -> bool;
    fn exists(&self, run_state_path: &Path) -> bool;
    fn load(&self, run_state_path: &Path) -> AppResult<TranscriptionRunState>;
    fn save(&self, run_state_path: &Path, state: &TranscriptionRunState) -> AppResult<()>;
    fn read_final_text(&self, final_txt_path: &Path) -> AppResult<Option<String>>;
    fn write_final_text(&self, final_txt_path: &Path, text: &str) -> AppResult<()>;
    /// The newest runs whose checkpoint loads.
    fn list(&self, limit: u32) -> AppResult<Vec<TranscriptionRunListItem>>;
    /// Moves a run's files aside, returning the folder they went to.
    fn archive(&self, run_state_path: &Path) -> AppResult<PathBuf>;
    fn delete(&self, run_state_path: &Path) -> AppResult<()>;
    /// Deletes all but the `keep` newest runs, returning how many went.
    fn delete_all_but_newest(&self, keep: u32) -> AppResult<u32>;
}
