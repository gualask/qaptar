use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::shared::kernel::error::AppResult;
use crate::transcription::application::preferences::TranscriptionDefaults;
use crate::transcription::domain::TranscriptionModel;

/// Where transcription keeps its defaults between launches.
pub trait TranscriptionPreferencesPort: Send + Sync {
    fn load(&self) -> TranscriptionDefaults;
    fn save(&self, defaults: &TranscriptionDefaults) -> AppResult<()>;
}

/// The models found outside the store, where they were found.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelLocations {
    pub cohere: Option<PathBuf>,
    pub parakeet: Option<PathBuf>,
}

impl ModelLocations {
    pub fn get(&self, model: TranscriptionModel) -> Option<&PathBuf> {
        match model {
            TranscriptionModel::Cohere => self.cohere.as_ref(),
            TranscriptionModel::Parakeet => self.parakeet.as_ref(),
        }
    }

    pub fn set(&mut self, model: TranscriptionModel, path: PathBuf) {
        let slot = match model {
            TranscriptionModel::Cohere => &mut self.cohere,
            TranscriptionModel::Parakeet => &mut self.parakeet,
        };
        *slot = Some(path);
    }
}

/// Where the model locations are kept between launches.
pub trait ModelLocationsPort: Send + Sync {
    fn load(&self) -> ModelLocations;
    fn save(&self, locations: &ModelLocations) -> AppResult<()>;
}
