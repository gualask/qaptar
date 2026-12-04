use std::sync::Arc;

use serde::Serialize;

use crate::features::recording::domain::{AudioProfile, CaptureMode, MicMode, OnLevelMeter};
pub use crate::shared::kernel::logging::{LogEntry, LogLevel};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(tag = "type")]
pub enum RecordingState {
    #[default]
    Idle,
    Starting {
        path: String,
    },
    Recording {
        path: String,
        started_at_ms: u64,
    },
    Stopping {
        path: String,
        requested_at_ms: u64,
    },
    Error {
        message: String,
    },
}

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
