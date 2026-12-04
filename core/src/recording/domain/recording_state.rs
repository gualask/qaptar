use std::sync::Arc;
use std::time::Duration;

use crate::shared::kernel::error::AppError;

/// How long a requested stop may take before the recording is force-stopped.
pub const STOP_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Default)]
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
        failure: RecordingFailure,
    },
}

#[derive(Debug, Clone)]
pub enum RecordingFailure {
    /// Stopped by force on reset, without waiting for the WAV to be finished.
    ForceStopped,
    /// The stop did not finish within `STOP_TIMEOUT`.
    StopTimedOut,
    Capture(Arc<AppError>),
}
