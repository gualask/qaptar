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

/// How a recording job ended.
#[derive(Debug, Clone)]
pub enum RecordingOutcome {
    /// The capture ran and its WAV was closed.
    Saved,
    /// Stopped before the capture started, for example while waiting for
    /// the app's audio: no WAV was written.
    StoppedBeforeCapture,
    Failed(RecordingFailure),
}

#[derive(Debug, Clone)]
pub enum RecordingFailure {
    /// Stopped by force on reset, without waiting for the WAV to be finished.
    ForceStopped,
    /// The stop did not finish within `STOP_TIMEOUT`.
    StopTimedOut,
    Capture(Arc<AppError>),
}
