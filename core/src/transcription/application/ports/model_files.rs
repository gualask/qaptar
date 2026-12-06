use std::path::Path;

use crate::shared::kernel::error::AppResult;
use crate::transcription::domain::HashedFile;

/// The files on the computer, read to tell the model's among them.
pub trait ModelFilesPort: Send + Sync {
    /// Whether `path` is a file of `size` bytes.
    fn has_file(&self, path: &Path, size: u64) -> bool;

    /// The files under `dir`, in every subfolder, whose size is one of
    /// `sizes`, with their blake3 hash. `on_bytes` gets the bytes hashed so
    /// far and the bytes to hash in all. Fails with `AppError::Cancelled`
    /// once `should_cancel` says so.
    fn hash_files(
        &self,
        dir: &Path,
        sizes: &[u64],
        on_bytes: &mut dyn FnMut(u64, u64),
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<Vec<HashedFile>>;
}
