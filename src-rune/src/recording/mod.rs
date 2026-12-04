//! The recording capability's interface: its screen, handlers and views.

pub mod capture_target_view;
pub mod handlers;
mod host;
mod levels;
pub mod live;
pub mod messages;
mod screen;
pub mod tray_icon;
pub mod view;

pub use host::RecordingHost;
pub use screen::RecordingScreen;
