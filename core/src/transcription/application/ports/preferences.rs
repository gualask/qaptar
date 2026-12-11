use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::shared::kernel::error::AppResult;
use crate::transcription::domain::{CatalogItem, TranscriptionModel, TranscriptionOptions};

/// Where transcription keeps its defaults between launches.
pub trait TranscriptionPreferencesPort: Send + Sync {
    fn load(&self) -> TranscriptionOptions;
    fn save(&self, defaults: &TranscriptionOptions) -> AppResult<()>;
}

/// The catalog files found outside the store, where they were found.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelLocations {
    pub cohere: Option<PathBuf>,
    pub cohere_nano: Option<PathBuf>,
    pub speech_detector: Option<PathBuf>,
    pub diarizer: Option<PathBuf>,
}

impl ModelLocations {
    pub fn get(&self, item: CatalogItem) -> Option<&PathBuf> {
        match item {
            CatalogItem::Model(TranscriptionModel::Cohere) => self.cohere.as_ref(),
            CatalogItem::Model(TranscriptionModel::CohereNano) => self.cohere_nano.as_ref(),
            CatalogItem::SpeechDetector => self.speech_detector.as_ref(),
            CatalogItem::Diarizer => self.diarizer.as_ref(),
        }
    }

    pub fn set(&mut self, item: CatalogItem, path: PathBuf) {
        let slot = match item {
            CatalogItem::Model(TranscriptionModel::Cohere) => &mut self.cohere,
            CatalogItem::Model(TranscriptionModel::CohereNano) => &mut self.cohere_nano,
            CatalogItem::SpeechDetector => &mut self.speech_detector,
            CatalogItem::Diarizer => &mut self.diarizer,
        };
        *slot = Some(path);
    }
}

/// Where the model locations are kept between launches.
pub trait ModelLocationsPort: Send + Sync {
    fn load(&self) -> ModelLocations;
    fn save(&self, locations: &ModelLocations) -> AppResult<()>;
}
