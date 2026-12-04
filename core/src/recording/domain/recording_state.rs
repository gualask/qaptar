use std::time::Duration;

use serde::Serialize;

/// How long a requested stop may take before the recording is force-stopped.
pub const STOP_TIMEOUT: Duration = Duration::from_secs(8);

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
