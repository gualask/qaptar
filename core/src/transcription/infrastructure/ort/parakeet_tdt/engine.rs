use std::collections::HashMap;
use std::sync::Mutex;

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    ResolvedModel, TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionEngineResponse,
};
use crate::transcription::domain::ParakeetEncoderBackend;
use crate::transcription::domain::Transcript;

use super::diagnostics::{WarningContext, build_warnings};
use super::model::load_model;
use super::postprocess::decode_text_and_segments;
use super::types::LoadedParakeetTdtModel;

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
        let ResolvedModel::ParakeetTdt(model) = req.model;
        if req
            .should_cancel
            .is_some_and(|should_cancel| should_cancel())
        {
            return Err(AppError::cancelled("transcription cancelled"));
        }

        let enc_backend = req.options.parakeet_tdt.encoder_backend;
        let cpu_threads = req.options.cpu_threads;
        // By the encoder's file: the variants share repository and commit.
        let key = format!(
            "{}#enc={}#cpu={}",
            model.encoder_model_path.display(),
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

        let mut models = self.models.lock().unwrap();
        let loaded = models.get_mut(&key).expect("inserted above");
        let decoded = loaded.decode_tokens(req.audio_16khz_mono_f32, req.should_cancel)?;
        let (text, segments) = decode_text_and_segments(
            &loaded.vocab,
            &decoded.tokens,
            &decoded.frame_indices,
            req.options.return_timestamps,
        );
        let warnings = build_warnings(WarningContext {
            language_hint: req.options.language.as_deref(),
            text: &text,
            token_count: decoded.tokens.len(),
            features_len: decoded.features_len,
            encoder_len: decoded.encoder_len,
            stats: decoded.stats,
            vocab: &loaded.vocab,
        });

        Ok(TranscriptionEngineResponse {
            transcript: Transcript { text, segments },
            warnings,
        })
    }

    fn clear_model_cache(&self) {
        self.clear_cache();
    }
}
