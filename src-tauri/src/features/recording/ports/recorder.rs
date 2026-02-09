use std::path::Path;

use crate::shared::error::AppResult;
use crate::domain::{AudioProfile, CaptureMode, MicMode, RecordingControls};

pub struct RecordToWavRequest<'a> {
    pub path: &'a Path,
    pub profile: AudioProfile,
    pub mode: CaptureMode,
    pub mic_mode: MicMode,
    pub render_device_id: Option<&'a str>,
    pub controls: &'a RecordingControls,
}

pub trait RecorderPort: Send + Sync {
    fn record_to_wav(&self, req: RecordToWavRequest<'_>) -> AppResult<()>;
}
