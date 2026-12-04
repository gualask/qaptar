use std::sync::Arc;

use crate::recording::domain::{AudioProfile, CaptureMode, MicMode, OnLevelMeter, RecordingState};
pub use crate::shared::kernel::logging::{LogEntry, LogLevel};

pub type OnRecordingStarted = Arc<dyn Fn(String) + Send + Sync + 'static>;
pub type OnRecordingFinished = Arc<dyn Fn(RecordingState, bool, String) + Send + Sync + 'static>;

pub struct StartRecordingRequest {
    pub profile: AudioProfile,
    pub mode: CaptureMode,
    pub mic_mode: MicMode,
    pub filestamp: Option<String>,
    pub render_device_id: Option<String>,
    pub wait_for_audio: bool,
    pub on_started: Option<OnRecordingStarted>,
    pub on_finished: Option<OnRecordingFinished>,
    pub on_level_meter: Option<OnLevelMeter>,
}
