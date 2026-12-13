use std::sync::Arc;
use std::time::Duration;

use crate::shared::kernel::error::AppError;

/// How long a requested stop may take before the recording is force-stopped.
pub const STOP_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Default)]
pub enum RecordingState {
    #[default]
    Idle,
    /// Creating the output folder, which may be on a slow remote disk, and
    /// choosing the WAV's name.
    Preparing,
    /// Getting the capture ready; for an app, waiting for its audio.
    Starting,
    Recording {
        started_at_ms: u64,
    },
    Stopping,
    Error {
        failure: RecordingFailure,
    },
}

/// How a recording job ended.
#[derive(Debug, Clone)]
pub enum RecordingOutcome {
    /// The capture ran and its WAV, at `path`, was closed.
    Saved { path: String },
    /// Stopped before the capture started, for example while waiting for
    /// the app's audio: no WAV was written.
    StoppedBeforeCapture,
    Failed {
        failure: RecordingFailure,
        /// The WAV the job would have written; none when the folder failed.
        path: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub enum RecordingFailure {
    /// The stop did not finish within `STOP_TIMEOUT`.
    StopTimedOut,
    Capture(Arc<AppError>),
}
