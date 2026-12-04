use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::shared::kernel::error::AppResult;
use crate::shared::preferences::{PreferenceSection, PreferencesStore};
use crate::transcription::application::ports::TranscriptionPreferencesPort;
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
