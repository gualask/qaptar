use std::path::PathBuf;

use crate::shared::kernel::error::AppResult;
use crate::transcription::domain::{ModelVariant, ParakeetModelFiles};

/// Where downloaded models are kept: the Hugging Face cache.
pub trait ModelStorePort: Send + Sync {
    /// The variant's files, when the store holds them all; never uses the
    /// network.
    fn find(&self, variant: &ModelVariant) -> Option<ParakeetModelFiles>;

    /// Downloads the files the store lacks, going on from a download left
    /// unfinished. `on_bytes` gets the bytes of the variant held so far.
    /// Fails with `AppError::Cancelled` once `should_cancel` says so.
    fn download(
        &self,
        variant: &ModelVariant,
        on_bytes: &mut dyn FnMut(u64),
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<ParakeetModelFiles>;
}

#[derive(Debug, Clone)]
pub struct ResolvedParakeetTdtModel {
    pub repo_id: String,
    pub revision: String,
    pub encoder_model_path: PathBuf,
    pub decoder_joint_model_path: PathBuf,
    pub vocab_txt_path: PathBuf,
}

#[derive(Debug, Clone)]
pub enum ResolvedModel {
    ParakeetTdt(ResolvedParakeetTdtModel),
}

impl ResolvedModel {
    pub fn repo_id(&self) -> &str {
        match self {
            Self::ParakeetTdt(model) => &model.repo_id,
        }
    }

    pub fn revision(&self) -> &str {
        match self {
            Self::ParakeetTdt(model) => &model.revision,
        }
    }
}
