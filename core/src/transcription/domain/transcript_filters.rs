//! What a run keeps of each chunk, whatever the model: chunks too quiet to
//! hold speech are not transcribed, and a transcript of punctuation alone
//! is dropped.

use serde::{Deserialize, Serialize};

/// Below this length a chunk keeps even a punctuation-only transcript: on so
/// little audio a single mark can be all that was said.
const MIN_AUDIO_TO_DROP_S: f32 = 3.0;

#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptFilters {
    pub skip_low_level: SkipLowLevelAudio,
    pub drop_punct_only: bool,
}

impl Default for TranscriptFilters {
    fn default() -> Self {
        Self {
            skip_low_level: SkipLowLevelAudio::default(),
            drop_punct_only: default_drop_punct_only(),
        }
    }
}

pub(super) fn default_drop_punct_only() -> bool {
    true
}

impl TranscriptFilters {
    /// Whether the chunk is too quiet to send to the model.
    pub fn skips(&self, audio: &[f32]) -> bool {
        let skip = &self.skip_low_level;
        if !skip.enabled {
            return false;
        }
        if audio.is_empty() {
            return true;
        }
        let mut sum_sq = 0.0f64;
        let mut peak_abs = 0.0f32;
        for &sample in audio {
            peak_abs = peak_abs.max(sample.abs());
            sum_sq += f64::from(sample) * f64::from(sample);
        }
        let rms = (sum_sq / audio.len() as f64).sqrt() as f32;
        rms < skip.rms_threshold && peak_abs < skip.peak_abs_threshold
    }

    /// Whether the chunk's transcript is to be dropped.
    pub fn drops(&self, text: &str, audio_s: f32) -> bool {
        if !self.drop_punct_only || audio_s < MIN_AUDIO_TO_DROP_S {
            return false;
        }
        let text = text.trim();
        !text.is_empty() && !text.chars().any(char::is_alphanumeric)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TranscriptFiltersPatch {
    pub skip_low_level: Option<SkipLowLevelAudioPatch>,
    pub drop_punct_only: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SkipLowLevelAudio {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_rms_threshold")]
    pub rms_threshold: f32,
    #[serde(default = "default_peak_abs_threshold")]
    pub peak_abs_threshold: f32,
}

pub(super) fn default_rms_threshold() -> f32 {
    0.004
}

pub(super) fn default_peak_abs_threshold() -> f32 {
    0.02
}

impl Default for SkipLowLevelAudio {
    fn default() -> Self {
        Self {
            enabled: false,
            rms_threshold: default_rms_threshold(),
            peak_abs_threshold: default_peak_abs_threshold(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SkipLowLevelAudioPatch {
    pub enabled: Option<bool>,
    pub rms_threshold: Option<f32>,
    pub peak_abs_threshold: Option<f32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skipping() -> TranscriptFilters {
        TranscriptFilters {
            skip_low_level: SkipLowLevelAudio {
                enabled: true,
                ..SkipLowLevelAudio::default()
            },
            ..TranscriptFilters::default()
        }
    }

    #[test]
    fn a_chunk_is_skipped_only_below_both_thresholds() {
        let filters = skipping();

        assert!(filters.skips(&[0.001; 1600]));
        assert!(filters.skips(&[]));
        assert!(!filters.skips(&[0.01; 1600]), "above the RMS threshold");
        let mut click = vec![0.0; 1600];
        click[800] = 0.5;
        assert!(!filters.skips(&click), "above the peak threshold");
        assert!(!TranscriptFilters::default().skips(&[0.0; 1600]), "off");
    }

    #[test]
    fn only_punctuation_on_three_seconds_or_more_is_dropped() {
        let filters = TranscriptFilters::default();

        assert!(filters.drops(" . , ", 3.0));
        assert!(!filters.drops(".", 2.9), "too short to judge");
        assert!(!filters.drops("Sì.", 30.0));
        assert!(!filters.drops("  ", 30.0), "nothing to drop");
        let off = TranscriptFilters {
            drop_punct_only: false,
            ..filters
        };
        assert!(!off.drops(".", 30.0));
    }
}
