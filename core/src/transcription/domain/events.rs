use std::path::PathBuf;

use crate::shared::kernel::logging::LogLevel;

/// What a running job reports along the way, for the user's log.
#[derive(Debug, Clone)]
pub enum TranscriptionEvent {
    DecodingWav {
        wav_path: PathBuf,
    },
    WavDecoded {
        duration_s: f32,
    },
    /// Only while the diagnostic log is on.
    AudioStats {
        peak_abs: f32,
        rms: f32,
        mean: f32,
    },
    ResolvingModel,
    ModelReady {
        repo_id: String,
        revision: String,
    },
    /// `number` counts from 1.
    TranscribingChunk {
        number: u32,
        total: u32,
    },
    ChunkFailed {
        number: u32,
        total: u32,
        error: String,
    },
    Cancelling,
    FinalizingTranscript,
    /// The model's KV cache failed and decoding fell back to the slower path.
    KvCacheFallback,
    EngineWarning(String),
}

impl TranscriptionEvent {
    pub fn level(&self) -> LogLevel {
        match self {
            Self::ChunkFailed { .. } => LogLevel::Error,
            Self::KvCacheFallback | Self::EngineWarning(_) => LogLevel::Warn,
            _ => LogLevel::Info,
        }
    }
}
