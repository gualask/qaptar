use std::path::Path;

use crate::shared::kernel::error::AppResult;
use crate::transcription::application::ports::ResolvedModel;
use crate::transcription::domain::{SpeakerTurn, Transcript, TranscriptionOptions};

/// The rate of the mono audio the engine transcribes.
pub const ENGINE_SAMPLE_RATE_HZ: u32 = 16_000;

/// How long the engine's audio lasts, in seconds.
pub fn engine_audio_seconds(audio_16khz_mono_f32: &[f32]) -> f32 {
    audio_16khz_mono_f32.len() as f32 / ENGINE_SAMPLE_RATE_HZ as f32
}

#[derive(Clone, Copy)]
pub struct TranscriptionEngineRequest<'a> {
    pub audio_16khz_mono_f32: &'a [f32],
    pub model: &'a ResolvedModel,
    pub options: &'a TranscriptionOptions,
    pub should_cancel: Option<&'a (dyn Fn() -> bool + Send + Sync)>,
}

/// What the engine wrote for a chunk.
#[derive(Debug, Clone)]
pub enum EngineTranscript {
    Whole(Transcript),
    /// What the engine had written when it stopped before the end of the
    /// chunk: it writes only so much text for one chunk, and a transcript
    /// that loops ends there too.
    CutShort(Transcript),
}

pub trait TranscriptionEnginePort: Send + Sync {
    /// Loads the model, unless it is loaded already, and names the device it
    /// computes on.
    fn load(&self, model: &ResolvedModel) -> AppResult<String>;

    /// Whether the model's speech detector hears speech in the audio.
    fn has_speech(&self, model: &ResolvedModel, audio_16khz_mono_f32: &[f32]) -> AppResult<bool>;

    /// Transcribes a chunk, loading the model first if needed, with the
    /// words' times when the options have `speaker_lines`. Fails with
    /// `AppError::Cancelled` once `should_cancel` says so, even mid-chunk.
    fn transcribe(&self, req: TranscriptionEngineRequest<'_>) -> AppResult<EngineTranscript>;

    /// Who speaks when in the whole recording, as the diarizer at
    /// `diarizer` hears it, in order of start. Fails with
    /// `AppError::Cancelled` once `should_cancel` says so.
    fn find_speakers(
        &self,
        diarizer: &Path,
        audio_16khz_mono_f32: &[f32],
        should_cancel: &(dyn Fn() -> bool + Send + Sync),
    ) -> AppResult<Vec<SpeakerTurn>>;

    fn clear_model_cache(&self) {}
}
