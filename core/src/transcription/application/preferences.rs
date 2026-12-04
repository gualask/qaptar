use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::shared::kernel::error::AppResult;
use crate::transcription::application::ports::TranscriptionPreferencesPort;
use crate::transcription::domain::{ParakeetEncoderBackend, ParakeetPrecisionOverride};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionDefaults {
    pub model_repo_id: String,
    pub model_revision: Option<String>,
    pub language: Option<String>,
    #[serde(default)]
    pub return_timestamps: bool,
    #[serde(default)]
    pub cpu_threads: u16,
    #[serde(default = "default_chunk_len_s")]
    pub chunk_len_s: f32,
    #[serde(default = "default_overlap_s")]
    pub overlap_s: f32,
    #[serde(default)]
    pub parakeet_tdt: ParakeetTdtDefaults,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParakeetTdtDefaults {
    #[serde(default)]
    pub skip_low_level_enabled: bool,
    #[serde(default = "default_skip_low_level_rms_threshold")]
    pub skip_low_level_rms_threshold: f32,
    #[serde(default = "default_skip_low_level_peak_abs_threshold")]
    pub skip_low_level_peak_abs_threshold: f32,
    #[serde(default = "default_drop_punct_only")]
    pub drop_punct_only: bool,
    #[serde(default)]
    pub encoder_backend: ParakeetEncoderBackend,
    #[serde(default)]
    pub precision_override: ParakeetPrecisionOverride,
}

impl Default for ParakeetTdtDefaults {
    fn default() -> Self {
        Self {
            skip_low_level_enabled: false,
            skip_low_level_rms_threshold: default_skip_low_level_rms_threshold(),
            skip_low_level_peak_abs_threshold: default_skip_low_level_peak_abs_threshold(),
            drop_punct_only: default_drop_punct_only(),
            encoder_backend: ParakeetEncoderBackend::Auto,
            precision_override: ParakeetPrecisionOverride::Auto,
        }
    }
}

fn default_chunk_len_s() -> f32 {
    30.0
}

fn default_overlap_s() -> f32 {
    3.0
}

fn default_skip_low_level_rms_threshold() -> f32 {
    0.004
}

fn default_skip_low_level_peak_abs_threshold() -> f32 {
    0.02
}

fn default_drop_punct_only() -> bool {
    true
}

impl Default for TranscriptionDefaults {
    fn default() -> Self {
        Self {
            model_repo_id: "istupakov/parakeet-tdt-0.6b-v3-onnx".to_string(),
            model_revision: None,
            language: None,
            return_timestamps: false,
            cpu_threads: 0,
            chunk_len_s: default_chunk_len_s(),
            overlap_s: default_overlap_s(),
            parakeet_tdt: ParakeetTdtDefaults::default(),
        }
    }
}

impl TranscriptionDefaults {
    fn normalized(self) -> Self {
        let chunk_len_s = normalize_chunk_len_s(self.chunk_len_s);
        let mut overlap_s = normalize_overlap_s(self.overlap_s);
        if overlap_s >= chunk_len_s {
            overlap_s = (chunk_len_s - 0.1).max(0.0);
        }
        Self {
            model_repo_id: self.model_repo_id.trim().to_string(),
            model_revision: non_blank(self.model_revision),
            language: non_blank(self.language),
            chunk_len_s,
            overlap_s,
            ..self
        }
    }
}

/// The transcription defaults, kept in memory and saved on every change.
pub struct TranscriptionPreferences {
    port: Arc<dyn TranscriptionPreferencesPort>,
    current: Mutex<TranscriptionDefaults>,
}

impl TranscriptionPreferences {
    /// Reads the saved defaults and writes them back.
    pub fn load(port: Arc<dyn TranscriptionPreferencesPort>) -> AppResult<Self> {
        let current = port.load();
        port.save(&current)?;
        Ok(Self {
            port,
            current: Mutex::new(current),
        })
    }

    pub fn get(&self) -> TranscriptionDefaults {
        self.current.lock().unwrap().clone()
    }

    pub fn set(&self, next: TranscriptionDefaults) -> AppResult<()> {
        let next = next.normalized();
        let mut current = self.current.lock().unwrap();
        self.port.save(&next)?;
        *current = next;
        Ok(())
    }

    pub fn reset(&self) -> AppResult<TranscriptionDefaults> {
        self.set(TranscriptionDefaults::default())?;
        Ok(self.get())
    }
}

fn non_blank(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn normalize_chunk_len_s(v: f32) -> f32 {
    if !v.is_finite() {
        return default_chunk_len_s();
    }
    v.clamp(5.0, 120.0)
}

fn normalize_overlap_s(v: f32) -> f32 {
    if !v.is_finite() {
        return default_overlap_s();
    }
    v.clamp(0.0, 30.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunking_is_clamped_and_overlap_stays_below_the_chunk() {
        let defaults = TranscriptionDefaults {
            model_repo_id: "  repo  ".into(),
            model_revision: Some(" ".into()),
            language: Some(" it ".into()),
            chunk_len_s: 2.0,
            overlap_s: 10.0,
            ..TranscriptionDefaults::default()
        }
        .normalized();
        assert_eq!(defaults.model_repo_id, "repo");
        assert_eq!(defaults.model_revision, None);
        assert_eq!(defaults.language.as_deref(), Some("it"));
        assert_eq!(defaults.chunk_len_s, 5.0);
        assert_eq!(defaults.overlap_s, 4.9);
    }
}
