//! The layout checkpoints keep options in. It predates the split of the
//! filters, which apply to every model, from Parakeet's own tuning, and stays
//! as it was so that saved runs keep loading.

use serde::{Deserialize, Serialize};

use super::transcript_filters::default_drop_punct_only;
use super::{
    DEFAULT_MAX_NEW_TOKENS, ModelRef, ModelRefPatch, ParakeetEncoderBackend,
    ParakeetPrecisionOverride, ParakeetTdtTuning, ParakeetTdtTuningPatch, SkipLowLevelAudio,
    SkipLowLevelAudioPatch, TranscriptFilters, TranscriptFiltersPatch, TranscriptionOptions,
    TranscriptionOptionsPatch,
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredOptions {
    model: ModelRef,
    language: Option<String>,
    return_timestamps: bool,
    #[serde(default = "default_max_new_tokens")]
    max_new_tokens: usize,
    #[serde(default)]
    cpu_threads: u16,
    #[serde(default)]
    parakeet_tdt: StoredParakeetTdt,
}

fn default_max_new_tokens() -> usize {
    DEFAULT_MAX_NEW_TOKENS
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredParakeetTdt {
    #[serde(default)]
    skip_low_level: SkipLowLevelAudio,
    #[serde(default = "default_drop_punct_only")]
    drop_punct_only: bool,
    #[serde(default)]
    encoder_backend: ParakeetEncoderBackend,
    #[serde(default)]
    precision_override: ParakeetPrecisionOverride,
}

impl Default for StoredParakeetTdt {
    fn default() -> Self {
        let filters = TranscriptFilters::default();
        let tuning = ParakeetTdtTuning::default();
        Self {
            skip_low_level: filters.skip_low_level,
            drop_punct_only: filters.drop_punct_only,
            encoder_backend: tuning.encoder_backend,
            precision_override: tuning.precision_override,
        }
    }
}

impl From<StoredOptions> for TranscriptionOptions {
    fn from(stored: StoredOptions) -> Self {
        let parakeet = stored.parakeet_tdt;
        Self {
            model: stored.model,
            language: stored.language,
            return_timestamps: stored.return_timestamps,
            max_new_tokens: stored.max_new_tokens,
            cpu_threads: stored.cpu_threads,
            filters: TranscriptFilters {
                skip_low_level: parakeet.skip_low_level,
                drop_punct_only: parakeet.drop_punct_only,
            },
            parakeet_tdt: ParakeetTdtTuning {
                encoder_backend: parakeet.encoder_backend,
                precision_override: parakeet.precision_override,
            },
        }
    }
}

impl From<TranscriptionOptions> for StoredOptions {
    fn from(options: TranscriptionOptions) -> Self {
        Self {
            model: options.model,
            language: options.language,
            return_timestamps: options.return_timestamps,
            max_new_tokens: options.max_new_tokens,
            cpu_threads: options.cpu_threads,
            parakeet_tdt: StoredParakeetTdt {
                skip_low_level: options.filters.skip_low_level,
                drop_punct_only: options.filters.drop_punct_only,
                encoder_backend: options.parakeet_tdt.encoder_backend,
                precision_override: options.parakeet_tdt.precision_override,
            },
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredOptionsPatch {
    model: Option<ModelRefPatch>,
    language: Option<Option<String>>,
    return_timestamps: Option<bool>,
    max_new_tokens: Option<usize>,
    parakeet_tdt: Option<StoredParakeetTdtPatch>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredParakeetTdtPatch {
    skip_low_level: Option<SkipLowLevelAudioPatch>,
    drop_punct_only: Option<bool>,
    encoder_backend: Option<ParakeetEncoderBackend>,
    precision_override: Option<ParakeetPrecisionOverride>,
}

impl From<StoredOptionsPatch> for TranscriptionOptionsPatch {
    fn from(stored: StoredOptionsPatch) -> Self {
        let parakeet = stored.parakeet_tdt;
        Self {
            model: stored.model,
            language: stored.language,
            return_timestamps: stored.return_timestamps,
            max_new_tokens: stored.max_new_tokens,
            filters: parakeet.clone().map(|p| TranscriptFiltersPatch {
                skip_low_level: p.skip_low_level,
                drop_punct_only: p.drop_punct_only,
            }),
            parakeet_tdt: parakeet.map(|p| ParakeetTdtTuningPatch {
                encoder_backend: p.encoder_backend,
                precision_override: p.precision_override,
            }),
        }
    }
}

impl From<TranscriptionOptionsPatch> for StoredOptionsPatch {
    fn from(patch: TranscriptionOptionsPatch) -> Self {
        let parakeet_tdt = (patch.filters.is_some() || patch.parakeet_tdt.is_some()).then(|| {
            let filters = patch.filters.unwrap_or_default();
            let tuning = patch.parakeet_tdt.unwrap_or_default();
            StoredParakeetTdtPatch {
                skip_low_level: filters.skip_low_level,
                drop_punct_only: filters.drop_punct_only,
                encoder_backend: tuning.encoder_backend,
                precision_override: tuning.precision_override,
            }
        });
        Self {
            model: patch.model,
            language: patch.language,
            return_timestamps: patch.return_timestamps,
            max_new_tokens: patch.max_new_tokens,
            parakeet_tdt,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn stored_options() -> Value {
        json!({
            "model": {"repo_id": "istupakov/parakeet-tdt-0.6b-v3-onnx", "revision": null},
            "language": "it",
            "return_timestamps": true,
            "max_new_tokens": 256,
            "cpu_threads": 2,
            "parakeet_tdt": {
                "skip_low_level": {"enabled": true, "rms_threshold": 0.0078125, "peak_abs_threshold": 0.03125},
                "drop_punct_only": false,
                "encoder_backend": "cpu_only",
                "precision_override": "quality"
            }
        })
    }

    #[test]
    fn options_are_read_and_written_in_the_stored_layout() {
        let options: TranscriptionOptions = serde_json::from_value(stored_options()).unwrap();

        assert!(options.filters.skip_low_level.enabled);
        assert_eq!(options.filters.skip_low_level.rms_threshold, 0.0078125);
        assert!(!options.filters.drop_punct_only);
        assert_eq!(
            options.parakeet_tdt.encoder_backend,
            ParakeetEncoderBackend::CpuOnly
        );
        assert_eq!(
            options.parakeet_tdt.precision_override,
            ParakeetPrecisionOverride::Quality
        );
        assert_eq!(serde_json::to_value(&options).unwrap(), stored_options());
    }

    #[test]
    fn a_patch_keeps_its_stored_layout() {
        for stored in [
            json!({}),
            json!({"parakeet_tdt": {}}),
            json!({"parakeet_tdt": {"drop_punct_only": false}}),
            json!({"parakeet_tdt": {"skip_low_level": {"enabled": true}, "encoder_backend": "auto"}}),
        ] {
            let patch: TranscriptionOptionsPatch = serde_json::from_value(stored.clone()).unwrap();
            let written = serde_json::to_value(&patch).unwrap();
            let read_back: TranscriptionOptionsPatch =
                serde_json::from_value(written.clone()).unwrap();
            assert_eq!(read_back, patch, "{stored}");
            assert_eq!(
                written
                    .get("parakeet_tdt")
                    .filter(|v| !v.is_null())
                    .is_some(),
                stored.get("parakeet_tdt").is_some(),
                "{stored}"
            );
        }
        let patch: TranscriptionOptionsPatch =
            serde_json::from_value(json!({"parakeet_tdt": {"drop_punct_only": false}})).unwrap();
        assert_eq!(patch.filters.unwrap().drop_punct_only, Some(false));
    }
}
