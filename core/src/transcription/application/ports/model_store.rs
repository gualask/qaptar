use std::path::PathBuf;

use crate::shared::kernel::error::AppResult;
use crate::transcription::domain::{CatalogFile, RunFiles, TranscriptionModel};

/// Where downloaded catalog files are kept: the Hugging Face cache.
pub trait ModelStorePort: Send + Sync {
    /// The file, when the store holds it; never uses the network.
    fn find(&self, file: &CatalogFile) -> Option<PathBuf>;

    /// Downloads the file, going on from a download left
    /// unfinished. `on_bytes` gets the bytes held so far. Fails with
    /// `AppError::Cancelled` once `should_cancel` says so.
    fn download(
        &self,
        file: &CatalogFile,
        on_bytes: &mut dyn FnMut(u64),
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<PathBuf>;
}

/// A model ready to load: which one, and where the files of its run are.
#[derive(Debug, Clone)]
pub struct ResolvedModel {
    pub model: TranscriptionModel,
    pub files: RunFiles<PathBuf>,
}
