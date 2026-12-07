use std::path::Path;

use crate::shared::audio::AudioSpec;
use crate::shared::kernel::error::AppResult;
use crate::transcription::domain::TranscriptionRunWavRef;

/// A WAV read from its start, a block of frames at a time, so a long
/// recording never has to fit in memory as it is on disk.
pub trait WavFrames {
    fn spec(&self) -> AudioSpec;
    /// The frames left to read when the WAV was opened.
    fn total_frames(&self) -> u64;
    /// The next `frames` frames or fewer, interleaved; empty at the end.
    fn read_next(&mut self, frames: usize) -> AppResult<Vec<f32>>;
}

pub trait WavSourcePort: Send + Sync {
    fn is_file(&self, path: &Path) -> bool;
    fn open_frames(&self, path: &Path) -> AppResult<Box<dyn WavFrames>>;
    /// Size and modification time, to detect a WAV changed under a checkpoint.
    fn fingerprint(&self, path: &Path) -> AppResult<TranscriptionRunWavRef>;
}
