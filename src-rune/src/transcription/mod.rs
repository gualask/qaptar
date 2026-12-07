//! The transcription capability's interface: its screen, handlers and views.

pub mod handlers;
mod host;
mod job_events;
mod job_view;
pub mod messages;
pub mod model_handlers;
mod models_view;
pub mod runs_view;
mod screen;
pub mod settings;
pub mod settings_view;
pub mod view;

pub use host::TranscriptionHost;
pub use screen::{ChunkPreview, Progress, TranscriptionScreen};
