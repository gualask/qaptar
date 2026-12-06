use std::path::PathBuf;

use crate::shared::kernel::error::AppResult;
use crate::transcription::domain::{CatalogModel, TranscriptionModel};

/// Where downloaded models are kept: the Hugging Face cache.
pub trait ModelStorePort: Send + Sync {
    /// The model's file, when the store holds it; never uses the network.
    fn find(&self, model: &CatalogModel) -> Option<PathBuf>;

    /// Downloads the model's file, going on from a download left
    /// unfinished. `on_bytes` gets the bytes held so far. Fails with
    /// `AppError::Cancelled` once `should_cancel` says so.
    fn download(
        &self,
        model: &CatalogModel,
        on_bytes: &mut dyn FnMut(u64),
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<PathBuf>;
}

/// A model ready to load: which one, and its file.
#[derive(Debug, Clone)]
pub struct ResolvedModel {
    pub model: TranscriptionModel,
    pub path: PathBuf,
}
