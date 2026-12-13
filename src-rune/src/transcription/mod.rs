//! The transcription capability's interface: its screen, handlers and views.

pub mod handlers;
mod host;
mod job_events;
mod job_view;
pub mod messages;
pub mod model_handlers;
pub mod models_view;
mod runs_handlers;
pub mod runs_view;
mod screen;
mod settings_handlers;
mod toolbar_view;
pub mod view;
pub mod wav_handlers;

pub use host::TranscriptionHost;
pub use screen::{ChunkPreview, Progress, RunStage, TranscriptionScreen};
