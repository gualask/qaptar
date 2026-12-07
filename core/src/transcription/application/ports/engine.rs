use crate::shared::kernel::error::AppResult;
use crate::transcription::application::ports::ResolvedModel;
use crate::transcription::domain::{Transcript, TranscriptionOptions};

/// The rate of the mono audio the engine transcribes.
pub const ENGINE_SAMPLE_RATE_HZ: u32 = 16_000;

pub struct TranscriptionEngineRequest<'a> {
    pub audio_16khz_mono_f32: &'a [f32],
    pub model: &'a ResolvedModel,
    pub options: &'a TranscriptionOptions,
    pub should_cancel: Option<&'a (dyn Fn() -> bool + Send + Sync)>,
}

pub trait TranscriptionEnginePort: Send + Sync {
    /// Loads the model for `options`, unless it is loaded already, and
    /// names the device it computes on.
    fn load(&self, model: &ResolvedModel, options: &TranscriptionOptions) -> AppResult<String>;

    /// Transcribes a chunk, loading the model first if needed. Fails with
    /// `AppError::Cancelled` once `should_cancel` says so, even mid-chunk.
    fn transcribe(&self, req: TranscriptionEngineRequest<'_>) -> AppResult<Transcript>;

    fn clear_model_cache(&self) {}
}
