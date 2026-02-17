use crate::features::transcription::ports::{
    ResolvedModel, TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionEngineResponse,
};
use crate::shared::error::AppResult;

use super::ort_parakeet_tdt_engine::OrtParakeetTdtEngine;
use super::ort_whisper_engine::OrtWhisperEngine;

pub struct OrtTranscriptionEngine {
    whisper: OrtWhisperEngine,
    parakeet_tdt: OrtParakeetTdtEngine,
}

impl OrtTranscriptionEngine {
    pub fn new() -> Self {
        Self {
            whisper: OrtWhisperEngine::new(),
            parakeet_tdt: OrtParakeetTdtEngine::new(),
        }
    }
}

impl Default for OrtTranscriptionEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TranscriptionEnginePort for OrtTranscriptionEngine {
    fn transcribe(
        &self,
        req: TranscriptionEngineRequest<'_>,
    ) -> AppResult<TranscriptionEngineResponse> {
        match req.model {
            ResolvedModel::Whisper(_) => self.whisper.transcribe(req),
            ResolvedModel::ParakeetTdt(_) => self.parakeet_tdt.transcribe(req),
        }
    }

    fn clear_model_cache(&self) {
        self.whisper.clear_model_cache();
        self.parakeet_tdt.clear_model_cache();
    }
}
