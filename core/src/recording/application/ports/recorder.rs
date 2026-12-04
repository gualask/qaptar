use std::path::Path;

use crate::recording::domain::{AudioProfile, CaptureMode, MicMode, RecordingControls};
use crate::shared::kernel::error::AppResult;

pub struct RecordToWavRequest<'a> {
    pub path: &'a Path,
    pub profile: AudioProfile,
    pub mode: CaptureMode,
    pub resolved_app_pid: Option<u32>,
    pub mic_mode: MicMode,
    pub render_device_id: Option<&'a str>,
    pub controls: &'a RecordingControls,
}

pub trait RecorderPort: Send + Sync {
    fn record_to_wav(&self, req: RecordToWavRequest<'_>) -> AppResult<()>;

    /// Whether this recorder can capture a single application (`CaptureMode::App`).
    fn supports_app_capture(&self) -> bool;

    /// Whether the user can choose the output device the system mix is taken
    /// from (`RecordToWavRequest::render_device_id`).
    fn supports_output_device_choice(&self) -> bool;
}
