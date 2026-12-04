use crate::recording::application::preferences::RecordingSettings;
use crate::shared::kernel::error::AppResult;

/// Where recording keeps its settings between launches.
pub trait RecordingPreferencesPort: Send + Sync {
    fn load(&self) -> RecordingSettings;
    fn save(&self, settings: &RecordingSettings) -> AppResult<()>;
}
