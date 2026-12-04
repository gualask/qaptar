use std::path::{Path, PathBuf};

use rune::Tx;

use super::RecordingScreen;
use crate::ui::UiHost;

/// What recording asks of the app that holds its screen. Recording reaches
/// transcription only through here.
pub trait RecordingHost: UiHost {
    fn recording(&self) -> &RecordingScreen;
    fn recording_mut(&mut self) -> &mut RecordingScreen;
    /// The recording state changed.
    fn recording_changed(&mut self);
    /// A recording was saved as `wav`.
    fn recording_saved(&mut self, wav: &Path);
    /// A recording can be handed to transcription now.
    fn can_transcribe(&self) -> bool;
    /// Hands `wav` to transcription and shows it.
    fn transcribe(&mut self, wav: PathBuf, tx: &mut Tx);
}
