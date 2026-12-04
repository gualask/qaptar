use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::recording::application::ports::RecordingPreferencesPort;
use crate::recording::application::preferences::RecordingSettings;
use crate::recording::domain::{AudioProfile, CaptureMode, MicMode};
use crate::shared::kernel::error::AppResult;
use crate::shared::preferences::{PreferenceSection, PreferencesStore};

/// The recording keys of `config.json`, as version 7 writes them.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct RecordingSection {
    output_dir: Option<String>,
    profile: String,
    #[serde(default)]
    capture_mode: CaptureMode,
    #[serde(default)]
    mic_mode: MicMode,
    #[serde(default)]
    render_gain_db: f32,
    #[serde(default)]
    mic_gain_db: f32,
    #[serde(default)]
    render_device_id: Option<String>,
}

impl Default for RecordingSection {
    fn default() -> Self {
        Self::from(&RecordingSettings::default())
    }
}

impl PreferenceSection for RecordingSection {}

impl From<&RecordingSettings> for RecordingSection {
    fn from(settings: &RecordingSettings) -> Self {
        let mut capture_mode = settings.capture_mode.clone();
        // The app to capture is chosen for each session, never saved.
        if let CaptureMode::App { selected_app } = &mut capture_mode {
            *selected_app = None;
        }
        Self {
            output_dir: settings
                .output_dir
                .as_ref()
                .map(|dir| dir.display().to_string()),
            profile: settings.profile.as_str().to_string(),
            capture_mode,
            mic_mode: settings.mic_mode,
            render_gain_db: settings.render_gain_db,
            mic_gain_db: settings.mic_gain_db,
            render_device_id: settings.render_device_id.clone(),
        }
    }
}

impl From<RecordingSection> for RecordingSettings {
    fn from(section: RecordingSection) -> Self {
        Self {
            output_dir: section.output_dir.map(PathBuf::from),
            profile: section.profile.parse().unwrap_or(AudioProfile::Speech),
            capture_mode: section.capture_mode,
            mic_mode: section.mic_mode,
            render_gain_db: section.render_gain_db,
            mic_gain_db: section.mic_gain_db,
            render_device_id: section.render_device_id,
        }
    }
}

pub struct StoredRecordingPreferences {
    store: Arc<PreferencesStore>,
}

impl StoredRecordingPreferences {
    pub fn new(store: Arc<PreferencesStore>) -> Self {
        Self { store }
    }
}

impl RecordingPreferencesPort for StoredRecordingPreferences {
    fn load(&self) -> RecordingSettings {
        self.store.read::<RecordingSection>().into()
    }

    fn save(&self, settings: &RecordingSettings) -> AppResult<()> {
        self.store.write(&RecordingSection::from(settings))
    }
}
