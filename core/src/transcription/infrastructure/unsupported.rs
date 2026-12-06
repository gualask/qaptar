use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    ModelStorePort, TranscriptionEnginePort, TranscriptionEngineRequest,
    TranscriptionEngineResponse,
};
use crate::transcription::domain::{ModelError, ModelVariant, ParakeetModelFiles};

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

/// Stands in for the store when there is no home folder for its cache.
pub struct UnsupportedModelStore;

impl ModelStorePort for UnsupportedModelStore {
    fn find(&self, _variant: &ModelVariant) -> Option<ParakeetModelFiles> {
        None
    }

    fn download(
        &self,
        _variant: &ModelVariant,
        _on_bytes: &mut dyn FnMut(u64),
        _should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<ParakeetModelFiles> {
        Err(AppError::from_rule(ModelError::Download(
            "no home folder for the Hugging Face cache".into(),
        )))
    }
}
