use std::path::PathBuf;

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::ModelStorePort;
use crate::transcription::domain::{CatalogModel, ModelError};

/// Stands in for the store when there is no home folder for its cache.
pub struct UnsupportedModelStore;

impl ModelStorePort for UnsupportedModelStore {
    fn find(&self, _model: &CatalogModel) -> Option<PathBuf> {
        None
    }

    fn download(
        &self,
        _model: &CatalogModel,
        _on_bytes: &mut dyn FnMut(u64),
        _should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<PathBuf> {
        Err(AppError::from_rule(ModelError::Download(
            "no home folder for the Hugging Face cache".into(),
        )))
    }
}
