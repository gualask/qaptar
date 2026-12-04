pub mod application;
pub mod domain;
pub mod infrastructure;

pub use application::diagnostics::{DiagnosticsPorts, DiagnosticsService};
pub use application::ports::RecordingPorts;
pub use application::preferences::{RecordingPreferences, RecordingSettings};
pub use application::service::RecordingService;
pub use application::system_query::{SystemQueryPorts, SystemQueryService};
pub use application::types::{
    CaptureCapabilities, ForceStopOutcome, LogEntry, LogLevel, OnRecordingFinished,
    OnRecordingForceStopped, OnRecordingStarted, StartRecordingRequest,
};
pub use application::wav_tools::{WavToolsPorts, WavToolsService};
pub use domain::RecordingState;
