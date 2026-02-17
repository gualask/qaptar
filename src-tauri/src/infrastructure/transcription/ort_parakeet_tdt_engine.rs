use std::collections::HashMap;
use std::sync::Mutex;

use crate::features::transcription::domain::ParakeetEncoderBackend;
use crate::features::transcription::domain::Transcript;
use crate::features::transcription::ports::{
    ResolvedModel, TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionEngineResponse,
};
use crate::shared::error::{AppError, AppResult};

use super::parakeet_tdt::diagnostics::{build_warnings, WarningContext};
use super::parakeet_tdt::model::load_model;
use super::parakeet_tdt::postprocess::decode_text_and_segments;
use super::parakeet_tdt::types::LoadedParakeetTdtModel;

pub struct OrtParakeetTdtEngine {
    models: Mutex<HashMap<String, LoadedParakeetTdtModel>>,
}

impl OrtParakeetTdtEngine {
    pub fn new() -> Self {
        Self {
            models: Mutex::new(HashMap::new()),
        }
    }

    pub fn clear_cache(&self) {
        self.models.lock().unwrap().clear();
    }
}

impl Default for OrtParakeetTdtEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TranscriptionEnginePort for OrtParakeetTdtEngine {
    fn transcribe(
        &self,
        req: TranscriptionEngineRequest<'_>,
    ) -> AppResult<TranscriptionEngineResponse> {
        let model = match req.model {
            ResolvedModel::ParakeetTdt(model) => model,
            _ => {
                return Err(AppError::invalid_input(
                    "Parakeet TDT engine received a non-Parakeet model",
                ));
            }
        };
        if req
            .should_cancel
            .is_some_and(|should_cancel| should_cancel())
        {
            return Err(AppError::cancelled("transcription cancelled"));
        }

        let enc_backend = req.options.parakeet_tdt.encoder_backend;
        let cpu_threads = req.options.cpu_threads;
        let key = format!(
            "{}@{}#enc={}#cpu={}",
            model.repo_id,
            model.revision,
            match enc_backend {
                ParakeetEncoderBackend::Auto => "auto",
                ParakeetEncoderBackend::CpuOnly => "cpu",
            },
            cpu_threads
        );
        if !self.models.lock().unwrap().contains_key(&key) {
            let loaded = load_model(model, enc_backend, cpu_threads)?;
            self.models.lock().unwrap().insert(key.clone(), loaded);
        }

        if should_skip_low_level(req.audio_16khz_mono_f32, &req.options.parakeet_tdt) {
            return Ok(TranscriptionEngineResponse {
                transcript: Transcript {
                    text: String::new(),
                    segments: req.options.return_timestamps.then_some(Vec::new()),
                },
                warnings: Vec::new(),
            });
        }

        let mut models = self.models.lock().unwrap();
        let loaded = models.get_mut(&key).expect("inserted above");
        let decoded = loaded.decode_tokens(req.audio_16khz_mono_f32, req.should_cancel)?;
        let (text, segments) = decode_text_and_segments(
            &loaded.vocab,
            &decoded.tokens,
            &decoded.frame_indices,
            req.options.return_timestamps,
        );
        let (text, segments, filtered_to_empty) = apply_post_filters(
            text,
            segments,
            decoded.features_len,
            &req.options.parakeet_tdt,
        );
        let warnings = if filtered_to_empty {
            Vec::new()
        } else {
            build_warnings(WarningContext {
                language_hint: req.options.language.as_deref(),
                text: &text,
                token_count: decoded.tokens.len(),
                features_len: decoded.features_len,
                encoder_input_len: decoded.encoder_input_len,
                encoder_len: decoded.encoder_len,
                stats: decoded.stats,
                vocab: &loaded.vocab,
            })
        };

        Ok(TranscriptionEngineResponse {
            transcript: Transcript { text, segments },
            warnings,
        })
    }

    fn clear_model_cache(&self) {
        self.clear_cache();
    }
}

fn should_skip_low_level(
    audio: &[f32],
    tuning: &crate::features::transcription::domain::ParakeetTdtTuning,
) -> bool {
    let skip = &tuning.skip_low_level;
    if !skip.enabled {
        return false;
    }
    if audio.is_empty() {
        return true;
    }
    let mut sum_sq = 0.0f64;
    let mut peak_abs = 0.0f32;
    for &s in audio {
        let a = s.abs();
        if a > peak_abs {
            peak_abs = a;
        }
        sum_sq += (s as f64) * (s as f64);
    }
    let rms = (sum_sq / audio.len().max(1) as f64).sqrt() as f32;
    rms < skip.rms_threshold && peak_abs < skip.peak_abs_threshold
}

fn apply_post_filters(
    text: String,
    segments: Option<Vec<crate::features::transcription::domain::Segment>>,
    features_len: i64,
    tuning: &crate::features::transcription::domain::ParakeetTdtTuning,
) -> (
    String,
    Option<Vec<crate::features::transcription::domain::Segment>>,
    bool,
) {
    if !tuning.drop_punct_only {
        return (text, segments, false);
    }
    // Avoid nuking legitimate single-character transcripts on very short audio.
    if features_len < 300 {
        return (text, segments, false);
    }
    let trimmed = text.trim();
    let is_punct_only = !trimmed.is_empty() && !trimmed.chars().any(|c| c.is_alphanumeric());
    if !is_punct_only {
        return (text, segments, false);
    }
    (String::new(), segments.map(|_| Vec::new()), true)
}
