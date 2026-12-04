use std::path::{Path, PathBuf};

use crate::shared::kernel::error::AppResult;

/// The folder recordings are written to.
pub trait RecordingOutputPort: Send + Sync {
    /// Where recordings go when no folder is configured.
    fn default_dir(&self) -> PathBuf;
    /// Creates `dir` if missing and returns it spelled as the user should see it.
    fn prepare_dir(&self, dir: &Path) -> AppResult<PathBuf>;
    /// Whether a file already uses `path`.
    fn is_taken(&self, path: &Path) -> bool;
}
