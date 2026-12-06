use serde::{Deserialize, Serialize};

use crate::shared::kernel::error::AppResult;
use crate::transcription::application::preferences::TranscriptionDefaults;
use crate::transcription::domain::ParakeetModelFiles;

/// Where transcription keeps its defaults between launches.
pub trait TranscriptionPreferencesPort: Send + Sync {
    fn load(&self) -> TranscriptionDefaults;
    fn save(&self, defaults: &TranscriptionDefaults) -> AppResult<()>;
}

/// The model variants found outside the store, where they were found.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelLocations {
    #[serde(default)]
    pub balanced: Option<ParakeetModelFiles>,
    #[serde(default)]
    pub quality: Option<ParakeetModelFiles>,
}

/// Where the model locations are kept between launches.
pub trait ModelLocationsPort: Send + Sync {
    fn load(&self) -> ModelLocations;
    fn save(&self, locations: &ModelLocations) -> AppResult<()>;
}
