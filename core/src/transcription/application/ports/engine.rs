use crate::shared::kernel::error::AppResult;
use crate::transcription::application::ports::ResolvedModel;
use crate::transcription::domain::{Transcript, TranscriptionOptions};

pub struct TranscriptionEngineRequest<'a> {
    pub audio_16khz_mono_f32: &'a [f32],
    pub model: &'a ResolvedModel,
    pub options: &'a TranscriptionOptions,
    pub should_cancel: Option<&'a (dyn Fn() -> bool + Send + Sync)>,
}

pub struct TranscriptionEngineResponse {
    pub transcript: Transcript,
    pub warnings: Vec<String>,
}

pub trait TranscriptionEnginePort: Send + Sync {
    fn transcribe(
        &self,
        req: TranscriptionEngineRequest<'_>,
    ) -> AppResult<TranscriptionEngineResponse>;

    fn clear_model_cache(&self) {}
}
