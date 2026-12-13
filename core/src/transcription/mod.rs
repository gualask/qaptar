pub mod application;
pub mod domain;
pub mod infrastructure;

pub use application::ports::TranscriptionPorts;
pub use application::preferences::TranscriptionPreferences;
pub use application::service::TranscriptionService;
pub use application::types::{
    FinalText, ModelJob, ModelJobOutcome, ModelJobRequest, ModelProgress, ModelStatus,
    OnModelJobFinished, OnModelProgress, OnTranscriptionChunk, OnTranscriptionEvent,
    OnTranscriptionFinished, OnTranscriptionProgress, ResumeTranscriptionRequest, StartOutcome,
    StartTranscriptionRequest, TranscriptionCallbacks, TranscriptionProgress, TranscriptionState,
};
