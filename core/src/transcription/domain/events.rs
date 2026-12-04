use std::fmt;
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

/// The English line of the diagnostic log; the user reads the shell's.
impl fmt::Display for TranscriptionEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DecodingWav { wav_path } => write!(f, "decoding WAV {}", wav_path.display()),
            Self::WavDecoded { duration_s } => write!(f, "WAV decoded ({duration_s:.1} s)"),
            Self::AudioStats {
                peak_abs,
                rms,
                mean,
            } => write!(
                f,
                "audio stats (mono 16 kHz): peak {peak_abs:.4}, rms {rms:.4}, mean {mean:.5}"
            ),
            Self::ResolvingModel => write!(f, "resolving model"),
            Self::ModelReady { repo_id, revision } => {
                write!(f, "model ready: {repo_id}@{revision}")
            }
            Self::TranscribingChunk { number, total } => {
                write!(f, "transcribing chunk {number}/{total}")
            }
            Self::ChunkFailed {
                number,
                total,
                error,
            } => write!(f, "chunk {number}/{total} failed: {error}"),
            Self::Cancelling => write!(f, "cancelling"),
            Self::FinalizingTranscript => write!(f, "finalizing transcript"),
            Self::KvCacheFallback => write!(f, "KV cache failed, using the fallback decoding"),
            Self::EngineWarning(warning) => write!(f, "engine warning: {warning}"),
        }
    }
}
