use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::shared::kernel::error::AppResult;
use crate::transcription::application::ports::TranscriptionPreferencesPort;
use crate::transcription::domain::{
    DEFAULT_MAX_NEW_TOKENS, ModelRef, ParakeetEncoderBackend, ParakeetPrecisionOverride,
    ParakeetTdtTuning, SkipLowLevelAudio, TranscriptionOptions,
};

/// Chunk length the defaults accept, in seconds.
pub const CHUNK_LEN_RANGE_S: RangeInclusive<f32> = 5.0..=120.0;
/// Overlap between chunks the defaults accept, in seconds; it must also stay
/// below the chunk length.
pub const OVERLAP_RANGE_S: RangeInclusive<f32> = 0.0..=30.0;
/// CPU threads the defaults accept; 0 lets the engine choose.
pub const MAX_CPU_THREADS: u16 = 64;
pub const RMS_THRESHOLD_RANGE: RangeInclusive<f32> = 0.0..=0.2;
pub const PEAK_THRESHOLD_RANGE: RangeInclusive<f32> = 0.0..=1.0;

/// The first value of edited defaults outside what transcription accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidDefaults {
    CpuThreads,
    ChunkLen,
    Overlap,
    OverlapNotBelowChunk,
    RmsThreshold,
    PeakThreshold,
}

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
    pub fn validate(&self) -> Result<(), InvalidDefaults> {
        let tuning = &self.parakeet_tdt;
        if self.cpu_threads > MAX_CPU_THREADS {
            return Err(InvalidDefaults::CpuThreads);
        }
        if !CHUNK_LEN_RANGE_S.contains(&self.chunk_len_s) {
            return Err(InvalidDefaults::ChunkLen);
        }
        if !OVERLAP_RANGE_S.contains(&self.overlap_s) {
            return Err(InvalidDefaults::Overlap);
        }
        if self.overlap_s >= self.chunk_len_s {
            return Err(InvalidDefaults::OverlapNotBelowChunk);
        }
        if !RMS_THRESHOLD_RANGE.contains(&tuning.skip_low_level_rms_threshold) {
            return Err(InvalidDefaults::RmsThreshold);
        }
        if !PEAK_THRESHOLD_RANGE.contains(&tuning.skip_low_level_peak_abs_threshold) {
            return Err(InvalidDefaults::PeakThreshold);
        }
        Ok(())
    }

    /// The options a new run starts with.
    pub fn to_options(&self) -> TranscriptionOptions {
        let tuning = &self.parakeet_tdt;
        TranscriptionOptions {
            model: ModelRef {
                repo_id: self.model_repo_id.clone(),
                revision: self.model_revision.clone(),
            },
            language: self.language.clone(),
            return_timestamps: self.return_timestamps,
            max_new_tokens: DEFAULT_MAX_NEW_TOKENS,
            cpu_threads: self.cpu_threads,
            parakeet_tdt: ParakeetTdtTuning {
                skip_low_level: SkipLowLevelAudio {
                    enabled: tuning.skip_low_level_enabled,
                    rms_threshold: tuning.skip_low_level_rms_threshold,
                    peak_abs_threshold: tuning.skip_low_level_peak_abs_threshold,
                },
                drop_punct_only: tuning.drop_punct_only,
                encoder_backend: tuning.encoder_backend,
                precision_override: tuning.precision_override,
            },
        }
    }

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
    v.clamp(*CHUNK_LEN_RANGE_S.start(), *CHUNK_LEN_RANGE_S.end())
}

fn normalize_overlap_s(v: f32) -> f32 {
    if !v.is_finite() {
        return default_overlap_s();
    }
    v.clamp(*OVERLAP_RANGE_S.start(), *OVERLAP_RANGE_S.end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_names_the_first_value_out_of_range() {
        let valid = TranscriptionDefaults::default();
        assert_eq!(valid.validate(), Ok(()));
        let with = |change: fn(&mut TranscriptionDefaults)| {
            let mut defaults = valid.clone();
            change(&mut defaults);
            defaults.validate()
        };
        assert_eq!(
            with(|d| d.cpu_threads = 65),
            Err(InvalidDefaults::CpuThreads)
        );
        assert_eq!(
            with(|d| d.chunk_len_s = 4.0),
            Err(InvalidDefaults::ChunkLen)
        );
        assert_eq!(with(|d| d.overlap_s = 31.0), Err(InvalidDefaults::Overlap));
        assert_eq!(
            with(|d| {
                d.chunk_len_s = 10.0;
                d.overlap_s = 10.0;
            }),
            Err(InvalidDefaults::OverlapNotBelowChunk)
        );
        assert_eq!(
            with(|d| d.parakeet_tdt.skip_low_level_rms_threshold = 0.3),
            Err(InvalidDefaults::RmsThreshold)
        );
        assert_eq!(
            with(|d| d.parakeet_tdt.skip_low_level_peak_abs_threshold = 1.5),
            Err(InvalidDefaults::PeakThreshold)
        );
    }

    #[test]
    fn options_carry_the_defaults_and_the_token_budget() {
        let defaults = TranscriptionDefaults {
            language: Some("it".into()),
            cpu_threads: 4,
            ..TranscriptionDefaults::default()
        };
        let options = defaults.to_options();
        assert_eq!(options.model.repo_id, defaults.model_repo_id);
        assert_eq!(options.language.as_deref(), Some("it"));
        assert_eq!(options.cpu_threads, 4);
        assert_eq!(options.max_new_tokens, DEFAULT_MAX_NEW_TOKENS);
        assert!(options.parakeet_tdt.drop_punct_only);
    }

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
