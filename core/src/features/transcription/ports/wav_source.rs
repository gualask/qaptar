use std::path::Path;

use crate::shared::audio::AudioSpec;
use crate::shared::kernel::error::AppResult;

pub struct DecodedWav {
    pub spec: AudioSpec,
    pub interleaved_f32: Vec<f32>,
}

pub trait WavSourcePort: Send + Sync {
    fn read_f32_interleaved(&self, path: &Path) -> AppResult<DecodedWav>;
}
