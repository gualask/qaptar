use crate::features::transcription::domain::ModelRef;
use crate::features::transcription::ports::{
    ModelDownloadProgress, ModelResolverPort, ResolveModelOptions, ResolvedModel,
    TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionEngineResponse,
};
use crate::shared::kernel::error::{AppError, AppResult};

pub struct UnsupportedTranscriptionEngine;

impl TranscriptionEnginePort for UnsupportedTranscriptionEngine {
    fn transcribe(
        &self,
        _req: TranscriptionEngineRequest<'_>,
    ) -> AppResult<TranscriptionEngineResponse> {
        Err(AppError::unsupported_platform(
            "transcription (engine not configured)",
        ))
    }
}

pub struct UnsupportedModelResolver {
    message: String,
}

impl UnsupportedModelResolver {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl ModelResolverPort for UnsupportedModelResolver {
    fn resolve_model(
        &self,
        _model: &ModelRef,
        _options: ResolveModelOptions,
        _on_progress: Option<&(dyn Fn(ModelDownloadProgress) + Send + Sync)>,
    ) -> AppResult<ResolvedModel> {
        Err(AppError::infrastructure(
            "transcription model resolver",
            self.message.clone(),
        ))
    }
}
