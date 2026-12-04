mod diagnostics_service;
pub mod domain;
pub mod dto;
mod naming;
pub mod ports;
mod service;
mod state;
mod system_query_service;
mod types;
pub(crate) mod usecases;
mod wav_tools_service;

pub use diagnostics_service::{DiagnosticsPorts, DiagnosticsService};
pub use ports::RecordingPorts;
pub use service::RecordingService;
pub use system_query_service::{SystemQueryPorts, SystemQueryService};
pub use types::{
    LogEntry, LogLevel, OnRecordingFinished, OnRecordingStarted, RecordingState,
    StartRecordingRequest,
};
pub use usecases::recording_start::validate_app_selector_for_capture;
pub use wav_tools_service::{WavToolsPorts, WavToolsService};
