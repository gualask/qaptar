use serde::Serialize;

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
