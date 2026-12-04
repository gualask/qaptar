use std::path::Path;

use crate::shared::audio::AudioSpec;
use crate::shared::kernel::error::AppResult;
use crate::transcription::domain::TranscriptionRunWavRef;

pub struct DecodedWav {
    pub spec: AudioSpec,
    pub interleaved_f32: Vec<f32>,
}

pub trait WavSourcePort: Send + Sync {
    fn is_file(&self, path: &Path) -> bool;
    fn read_f32_interleaved(&self, path: &Path) -> AppResult<DecodedWav>;
    /// Size and modification time, to detect a WAV changed under a checkpoint.
    fn fingerprint(&self, path: &Path) -> AppResult<TranscriptionRunWavRef>;
}
