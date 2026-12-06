use std::path::Path;

use super::TranscriptionScreen;
use crate::ui::UiHost;

/// What transcription asks of the app that holds its screen.
pub trait TranscriptionHost: UiHost {
    fn transcription(&self) -> &TranscriptionScreen;
    fn transcription_mut(&mut self) -> &mut TranscriptionScreen;
    /// The last WAV recorded in this session, offered as input.
    fn last_recording(&self) -> Option<&Path>;
}
