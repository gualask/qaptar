//! The recording capability's interface: its screen, handlers and views.

pub mod app_picker_handlers;
mod app_picker_view;
pub mod capture_target_view;
pub mod handlers;
mod host;
mod levels;
pub mod live;
pub mod messages;
mod screen;
pub mod settings_handlers;
pub mod tray_icon;
pub mod view;

pub use host::RecordingHost;
use host::open_menu;
pub use screen::RecordingScreen;
