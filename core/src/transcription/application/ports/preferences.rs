use crate::shared::kernel::error::AppResult;
use crate::transcription::application::preferences::TranscriptionDefaults;

/// Where transcription keeps its defaults between launches.
pub trait TranscriptionPreferencesPort: Send + Sync {
    fn load(&self) -> TranscriptionDefaults;
    fn save(&self, defaults: &TranscriptionDefaults) -> AppResult<()>;
}
