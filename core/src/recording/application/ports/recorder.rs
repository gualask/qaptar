use std::path::Path;

use crate::recording::domain::{AppSelector, AudioProfile, MicMode, RecordingControls};
use crate::shared::kernel::error::AppResult;

/// A request reaches the recorder only after selection and PID resolution.
/// A missing app or PID can never turn an app recording into a system mix.
#[derive(Debug, PartialEq, Eq)]
pub enum ResolvedCaptureTarget {
    SystemMix,
    App { selection: AppSelector, pid: u32 },
}

pub struct RecordToWavRequest<'a> {
    pub path: &'a Path,
    pub profile: AudioProfile,
    pub target: ResolvedCaptureTarget,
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
