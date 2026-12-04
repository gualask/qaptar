use std::path::Path;

use crate::shared::kernel::error::AppResult;
use crate::transcription::domain::TranscriptionRunState;

/// Where a run's checkpoint and final transcript are kept.
pub trait RunStorePort: Send + Sync {
    fn exists(&self, run_state_path: &Path) -> bool;
    fn load(&self, run_state_path: &Path) -> AppResult<TranscriptionRunState>;
    fn save(&self, run_state_path: &Path, state: &TranscriptionRunState) -> AppResult<()>;
    fn write_final_text(&self, final_txt_path: &Path, text: &str) -> AppResult<()>;
}
