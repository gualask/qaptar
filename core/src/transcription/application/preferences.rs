use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::shared::kernel::error::AppResult;
use crate::transcription::application::ports::TranscriptionPreferencesPort;
use crate::transcription::domain::{
    ComputeBackend, DEFAULT_LANGUAGE, LANGUAGES, TranscriptFilters, TranscriptionModel,
    TranscriptionOptions,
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
    Language,
    CpuThreads,
    ChunkLen,
    Overlap,
    OverlapNotBelowChunk,
    RmsThreshold,
    PeakThreshold,
}

/// The options and chunking a new run starts with, as `config.json` keeps them.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TranscriptionDefaults {
    pub model: TranscriptionModel,
    /// One of [`LANGUAGES`].
    pub language: String,
    pub cpu_threads: u16,
    pub backend: ComputeBackend,
    pub chunk_len_s: f32,
    pub overlap_s: f32,
    pub filters: TranscriptFilters,
}

const DEFAULT_CHUNK_LEN_S: f32 = 30.0;
const DEFAULT_OVERLAP_S: f32 = 3.0;

impl Default for TranscriptionDefaults {
    fn default() -> Self {
        let options = TranscriptionOptions::default();
        Self {
            model: options.model,
            language: options.language,
            cpu_threads: options.cpu_threads,
            backend: options.backend,
            chunk_len_s: DEFAULT_CHUNK_LEN_S,
            overlap_s: DEFAULT_OVERLAP_S,
            filters: options.filters,
        }
    }
}

impl TranscriptionDefaults {
    pub fn validate(&self) -> Result<(), InvalidDefaults> {
        let skip = &self.filters.skip_low_level;
        if !LANGUAGES.contains(&self.language.as_str()) {
            return Err(InvalidDefaults::Language);
        }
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
        if !RMS_THRESHOLD_RANGE.contains(&skip.rms_threshold) {
            return Err(InvalidDefaults::RmsThreshold);
        }
        if !PEAK_THRESHOLD_RANGE.contains(&skip.peak_abs_threshold) {
            return Err(InvalidDefaults::PeakThreshold);
        }
        Ok(())
    }

    /// The options a new run starts with.
    pub fn to_options(&self) -> TranscriptionOptions {
        TranscriptionOptions {
            model: self.model,
            language: self.language.clone(),
            cpu_threads: self.cpu_threads,
            backend: self.backend,
            filters: self.filters.clone(),
        }
    }

    fn normalized(self) -> Self {
        let chunk_len_s = normalize_chunk_len_s(self.chunk_len_s);
        let mut overlap_s = normalize_overlap_s(self.overlap_s);
        if overlap_s >= chunk_len_s {
            overlap_s = (chunk_len_s - 0.1).max(0.0);
        }
        let language = self.language.trim().to_lowercase();
        let language = if LANGUAGES.contains(&language.as_str()) {
            language
        } else {
            DEFAULT_LANGUAGE.to_string()
        };
        Self {
            language,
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
        let current = port.load().normalized();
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

fn normalize_chunk_len_s(v: f32) -> f32 {
    if !v.is_finite() {
        return DEFAULT_CHUNK_LEN_S;
    }
    v.clamp(*CHUNK_LEN_RANGE_S.start(), *CHUNK_LEN_RANGE_S.end())
}

fn normalize_overlap_s(v: f32) -> f32 {
    if !v.is_finite() {
        return DEFAULT_OVERLAP_S;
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
            with(|d| d.filters.skip_low_level.rms_threshold = 0.3),
            Err(InvalidDefaults::RmsThreshold)
        );
        assert_eq!(
            with(|d| d.filters.skip_low_level.peak_abs_threshold = 1.5),
            Err(InvalidDefaults::PeakThreshold)
        );
    }

    #[test]
    fn a_language_cohere_does_not_know_is_refused() {
        let defaults = TranscriptionDefaults {
            language: "bg".into(),
            ..TranscriptionDefaults::default()
        };
        assert_eq!(defaults.validate(), Err(InvalidDefaults::Language));
    }

    #[test]
    fn options_carry_the_defaults() {
        let defaults = TranscriptionDefaults {
            model: TranscriptionModel::Parakeet,
            language: "en".into(),
            cpu_threads: 4,
            backend: ComputeBackend::CpuOnly,
            ..TranscriptionDefaults::default()
        };
        let options = defaults.to_options();
        assert_eq!(options.model, TranscriptionModel::Parakeet);
        assert_eq!(options.language, "en");
        assert_eq!(options.cpu_threads, 4);
        assert_eq!(options.backend, ComputeBackend::CpuOnly);
        assert!(options.filters.drop_punct_only);
    }

    #[test]
    fn the_default_is_cohere_in_italian() {
        let options = TranscriptionDefaults::default().to_options();
        assert_eq!(options.model, TranscriptionModel::Cohere);
        assert_eq!(options.language, "it");
    }

    #[test]
    fn chunking_is_clamped_and_overlap_stays_below_the_chunk() {
        let defaults = TranscriptionDefaults {
            chunk_len_s: 2.0,
            overlap_s: 10.0,
            ..TranscriptionDefaults::default()
        }
        .normalized();
        assert_eq!(defaults.chunk_len_s, 5.0);
        assert_eq!(defaults.overlap_s, 4.9);
    }

    #[test]
    fn an_unknown_language_falls_back_to_italian() {
        let normalized = |language: &str| {
            TranscriptionDefaults {
                language: language.into(),
                ..TranscriptionDefaults::default()
            }
            .normalized()
            .language
        };
        assert_eq!(normalized(" EN "), "en");
        assert_eq!(normalized("xx"), "it");
    }

    #[test]
    fn missing_keys_read_as_the_defaults() {
        let defaults: TranscriptionDefaults =
            serde_json::from_value(serde_json::json!({"model": "parakeet"})).unwrap();
        assert_eq!(defaults.model, TranscriptionModel::Parakeet);
        assert_eq!(defaults.language, "it");
        assert_eq!(defaults.chunk_len_s, 30.0);
    }
}
