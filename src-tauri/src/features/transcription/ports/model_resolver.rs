use std::path::PathBuf;

use serde::Serialize;

use crate::features::transcription::domain::{ModelRef, ParakeetResolvedPrecision};
use crate::shared::error::AppResult;

#[derive(Debug, Clone, Copy, Default)]
pub struct ResolveModelOptions {
    /// When `None`, parakeet falls back to `Quality` (FP32 encoder).
    pub parakeet_precision: Option<ParakeetResolvedPrecision>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedModelKind {
    Whisper,
    ParakeetTdt,
}

#[derive(Debug, Clone)]
pub struct ResolvedWhisperModel {
    pub repo_id: String,
    pub revision: String,
    pub encoder_model_path: PathBuf,
    pub decoder_model_path: PathBuf,
    pub decoder_with_past_model_path: Option<PathBuf>,
    pub config_json_path: PathBuf,
    pub tokenizer_json_path: PathBuf,
    pub tokenizer_config_json_path: Option<PathBuf>,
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
    Whisper(ResolvedWhisperModel),
    ParakeetTdt(ResolvedParakeetTdtModel),
}

impl ResolvedModel {
    pub fn kind(&self) -> ResolvedModelKind {
        match self {
            Self::Whisper(_) => ResolvedModelKind::Whisper,
            Self::ParakeetTdt(_) => ResolvedModelKind::ParakeetTdt,
        }
    }

    pub fn repo_id(&self) -> &str {
        match self {
            Self::Whisper(model) => &model.repo_id,
            Self::ParakeetTdt(model) => &model.repo_id,
        }
    }

    pub fn revision(&self) -> &str {
        match self {
            Self::Whisper(model) => &model.revision,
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
