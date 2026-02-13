use std::path::PathBuf;

use serde::Serialize;

use crate::features::transcription::domain::ModelRef;
use crate::shared::error::AppResult;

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

#[derive(Debug, Clone, Serialize)]
pub struct ModelDownloadProgress {
    pub filename: String,
    pub current_size: u64,
    pub total_size: u64,
    pub percent: u8,
    pub done: bool,
}

pub trait ModelResolverPort: Send + Sync {
    fn resolve_whisper_model(
        &self,
        model: &ModelRef,
        on_progress: Option<&(dyn Fn(ModelDownloadProgress) + Send + Sync)>,
    ) -> AppResult<ResolvedWhisperModel>;
}
