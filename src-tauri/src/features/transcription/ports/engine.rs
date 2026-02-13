use crate::features::transcription::domain::{Transcript, TranscriptionOptions};
use crate::features::transcription::ports::ResolvedWhisperModel;
use crate::shared::error::AppResult;

pub struct TranscriptionEngineRequest<'a> {
    pub audio_16khz_mono_f32: &'a [f32],
    pub model: &'a ResolvedWhisperModel,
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
