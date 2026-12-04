use std::path::PathBuf;

use serde::Serialize;

use crate::features::transcription::domain::{ModelRef, ParakeetResolvedPrecision};
use crate::shared::kernel::error::AppResult;

#[derive(Debug, Clone, Copy, Default)]
pub struct ResolveModelOptions {
    /// When `None`, parakeet falls back to `Quality` (FP32 encoder).
    pub parakeet_precision: Option<ParakeetResolvedPrecision>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedModelKind {
    ParakeetTdt,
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
    pub fn kind(&self) -> ResolvedModelKind {
        match self {
            Self::ParakeetTdt(_) => ResolvedModelKind::ParakeetTdt,
        }
    }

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

#[derive(Debug, Clone, Serialize)]
pub struct ModelDownloadProgress {
    pub filename: String,
    pub current_size: u64,
    pub total_size: u64,
    pub percent: u8,
    pub done: bool,
}

pub trait ModelResolverPort: Send + Sync {
    fn resolve_model(
        &self,
        model: &ModelRef,
        options: ResolveModelOptions,
        on_progress: Option<&ModelDownloadProgressFn>,
    ) -> AppResult<ResolvedModel>;
}

pub type ModelDownloadProgressFn = dyn Fn(ModelDownloadProgress) + Send + Sync;
