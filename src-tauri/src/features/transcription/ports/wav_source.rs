use std::path::Path;

use crate::domain::AudioSpec;
use crate::shared::error::AppResult;

pub struct DecodedWav {
    pub spec: AudioSpec,
    pub interleaved_f32: Vec<f32>,
}

pub trait WavSourcePort: Send + Sync {
    fn read_f32_interleaved(&self, path: &Path) -> AppResult<DecodedWav>;
}
