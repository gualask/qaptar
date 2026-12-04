use crate::shared::kernel::error::AppResult;
use crate::transcription::application::ports::{
    ResolvedModel, TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionEngineResponse,
};

use super::ort_parakeet_tdt_engine::OrtParakeetTdtEngine;

pub struct OrtTranscriptionEngine {
    parakeet_tdt: OrtParakeetTdtEngine,
}

impl OrtTranscriptionEngine {
    pub fn new() -> Self {
        Self {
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
            ResolvedModel::ParakeetTdt(_) => self.parakeet_tdt.transcribe(req),
        }
    }

    fn clear_model_cache(&self) {
        self.parakeet_tdt.clear_model_cache();
    }
}
