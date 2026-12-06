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
    /// `device` is where the model computes, as the engine names it.
    ModelReady {
        repo_id: String,
        revision: String,
        device: String,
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
    EngineWarning(EngineWarning),
}

/// What the engine noticed about a chunk's transcript.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineWarning {
    /// The transcript is empty or almost all punctuation. `details` says
    /// which, for the log.
    SuspiciousTranscript { details: String },
}

/// Below this length an empty or punctuation-only transcript is expected:
/// a short chunk may hold nothing to say.
const MIN_AUDIO_TO_SUSPECT_S: f32 = 3.0;

impl EngineWarning {
    /// The warning a chunk's transcript deserves, if any.
    pub fn for_transcript(text: &str, audio_s: f32) -> Option<Self> {
        if audio_s < MIN_AUDIO_TO_SUSPECT_S {
            return None;
        }
        let text = text.trim();
        let kind = if text.is_empty() {
            "empty"
        } else if !text.chars().any(char::is_alphanumeric) {
            "punctuation only"
        } else {
            return None;
        };
        Some(Self::SuspiciousTranscript {
            details: format!("{kind}, {audio_s:.1} s of audio"),
        })
    }
}

impl fmt::Display for EngineWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SuspiciousTranscript { details } => {
                write!(f, "suspicious transcript for this chunk ({details})")
            }
        }
    }
}

impl TranscriptionEvent {
    pub fn level(&self) -> LogLevel {
        match self {
            Self::ChunkFailed { .. } => LogLevel::Error,
            Self::EngineWarning(_) => LogLevel::Warn,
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
            Self::ModelReady {
                repo_id,
                revision,
                device,
            } => write!(f, "model ready: {repo_id}@{revision} on {device}"),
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
            Self::EngineWarning(warning) => write!(f, "engine warning: {warning}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_or_punctuation_only_transcript_of_enough_audio_is_suspicious() {
        assert!(EngineWarning::for_transcript("  ", 30.0).is_some());
        assert!(EngineWarning::for_transcript(" . ? ", 30.0).is_some());
        assert_eq!(EngineWarning::for_transcript("Sì.", 30.0), None);
        assert_eq!(EngineWarning::for_transcript("", 2.9), None);
    }
}
