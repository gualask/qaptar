use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::shared::kernel::error::AppResult;
use crate::shared::preferences::{PreferenceSection, PreferencesStore};
use crate::transcription::application::ports::{
    ModelLocations, ModelLocationsPort, TranscriptionPreferencesPort,
};
use crate::transcription::application::preferences::TranscriptionDefaults;

/// The `transcription_defaults` key of `config.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct TranscriptionSection {
    #[serde(default)]
    transcription_defaults: TranscriptionDefaults,
}

impl PreferenceSection for TranscriptionSection {}

pub struct StoredTranscriptionPreferences {
    store: Arc<PreferencesStore>,
}

impl StoredTranscriptionPreferences {
    pub fn new(store: Arc<PreferencesStore>) -> Self {
        Self { store }
    }
}

impl TranscriptionPreferencesPort for StoredTranscriptionPreferences {
    fn load(&self) -> TranscriptionDefaults {
        self.store
            .read::<TranscriptionSection>()
            .transcription_defaults
    }

    fn save(&self, defaults: &TranscriptionDefaults) -> AppResult<()> {
        self.store.write(&TranscriptionSection {
            transcription_defaults: defaults.clone(),
        })
    }
}

/// The `transcription_models` key of `config.json`: where the model was
/// found outside the Hugging Face cache. Kept apart from the defaults, so
/// that it never reaches a run's options or its checkpoint.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ModelsSection {
    #[serde(default)]
    transcription_models: ModelLocations,
}

impl PreferenceSection for ModelsSection {}

pub struct StoredModelLocations {
    store: Arc<PreferencesStore>,
}

impl StoredModelLocations {
    pub fn new(store: Arc<PreferencesStore>) -> Self {
        Self { store }
    }
}

impl ModelLocationsPort for StoredModelLocations {
    fn load(&self) -> ModelLocations {
        self.store.read::<ModelsSection>().transcription_models
    }

    fn save(&self, locations: &ModelLocations) -> AppResult<()> {
        self.store.write(&ModelsSection {
            transcription_models: locations.clone(),
        })
    }
}
