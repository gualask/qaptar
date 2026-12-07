//! The application: the state that holds every screen, the layout, and the
//! maintenance panel that composes the modules' sections.

pub mod maintenance;
pub mod state;
pub mod top_bar;
pub mod view;

use qaptar_core::shared::kernel::error::AppError;

use crate::ui::errors::{UserText, core_error_text};

/// A module's own errors read as that module words them; the rest as the
/// shared texts do.
impl UserText for AppError {
    fn user_text(&self) -> String {
        crate::transcription::messages::rule_text(self)
            .or_else(|| crate::recording::messages::rule_text(self))
            .unwrap_or_else(|| core_error_text(self))
    }
}
