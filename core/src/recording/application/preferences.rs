use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::recording::application::ports::RecordingPreferencesPort;
use crate::recording::domain::{AudioProfile, CaptureMode, MicMode};
use crate::shared::kernel::error::AppResult;

#[derive(Debug, Clone)]
pub struct RecordingSettings {
    pub output_dir: Option<PathBuf>,
    pub profile: AudioProfile,
    pub capture_mode: CaptureMode,
    pub mic_mode: MicMode,
    pub render_gain_db: f32,
    pub mic_gain_db: f32,
    pub render_device_id: Option<String>,
}

impl Default for RecordingSettings {
    fn default() -> Self {
        Self {
            output_dir: None,
            profile: AudioProfile::Speech,
            capture_mode: CaptureMode::default(),
            mic_mode: MicMode::default(),
            render_gain_db: 0.0,
            mic_gain_db: 0.0,
            render_device_id: None,
        }
    }
}

impl RecordingSettings {
    fn normalized(mut self) -> Self {
        self.render_gain_db = normalize_gain_db(self.render_gain_db);
        self.mic_gain_db = normalize_gain_db(self.mic_gain_db);
        self.render_device_id = self
            .render_device_id
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty());
        self
    }
}

/// The recording settings, kept in memory and saved on every change.
pub struct RecordingPreferences {
    port: Arc<dyn RecordingPreferencesPort>,
    current: Mutex<RecordingSettings>,
}

impl RecordingPreferences {
    /// Reads the saved settings and writes them back normalized.
    pub fn load(port: Arc<dyn RecordingPreferencesPort>) -> AppResult<Self> {
        let current = port.load().normalized();
        port.save(&current)?;
        Ok(Self {
            port,
            current: Mutex::new(current),
        })
    }

    pub fn get(&self) -> RecordingSettings {
        self.current.lock().unwrap().clone()
    }

    pub fn output_dir(&self) -> Option<PathBuf> {
        self.current.lock().unwrap().output_dir.clone()
    }

    pub fn gains_db(&self) -> (f32, f32) {
        let current = self.current.lock().unwrap();
        (current.render_gain_db, current.mic_gain_db)
    }

    pub fn set_profile(&self, profile: AudioProfile) -> AppResult<()> {
        self.update(|s| s.profile = profile)
    }

    pub fn set_output_dir(&self, output_dir: Option<PathBuf>) -> AppResult<()> {
        self.update(|s| s.output_dir = output_dir)
    }

    pub fn set_capture_mode(&self, capture_mode: CaptureMode) -> AppResult<()> {
        self.update(|s| s.capture_mode = capture_mode)
    }

    pub fn set_mic_mode(&self, mic_mode: MicMode) -> AppResult<()> {
        self.update(|s| s.mic_mode = mic_mode)
    }

    pub fn set_gains_db(&self, render_gain_db: f32, mic_gain_db: f32) -> AppResult<()> {
        self.update(|s| {
            s.render_gain_db = render_gain_db;
            s.mic_gain_db = mic_gain_db;
        })
    }

    pub fn set_render_device_id(&self, render_device_id: Option<String>) -> AppResult<()> {
        self.update(|s| s.render_device_id = render_device_id)
    }

    pub fn reset(&self) -> AppResult<RecordingSettings> {
        self.update(|s| *s = RecordingSettings::default())?;
        Ok(self.get())
    }

    fn update(&self, change: impl FnOnce(&mut RecordingSettings)) -> AppResult<()> {
        let mut current = self.current.lock().unwrap();
        let mut next = current.clone();
        change(&mut next);
        let next = next.normalized();
        self.port.save(&next)?;
        *current = next;
        Ok(())
    }
}

fn normalize_gain_db(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    db.clamp(-60.0, 24.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gains_are_clamped_and_blank_device_is_dropped() {
        let settings = RecordingSettings {
            render_gain_db: 40.0,
            mic_gain_db: f32::NAN,
            render_device_id: Some("   ".into()),
            ..RecordingSettings::default()
        }
        .normalized();
        assert_eq!(settings.render_gain_db, 24.0);
        assert_eq!(settings.mic_gain_db, 0.0);
        assert_eq!(settings.render_device_id, None);
    }
}
