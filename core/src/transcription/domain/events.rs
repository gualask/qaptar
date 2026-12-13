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
    /// The WAV is being transcribed again: its old run went to `dir`.
    OldRunArchived {
        dir: PathBuf,
    },
    /// `number` is the chunk's `chunk_number`: it counts from 1.
    TranscribingChunk {
        number: u32,
        total: u32,
    },
    /// The speech detector heard no speech in the chunk: it is left
    /// without a text and the model does not run on it.
    ChunkWithoutSpeech {
        number: u32,
        total: u32,
        audio_s: f32,
    },
    ChunkFailed {
        number: u32,
        total: u32,
        error: String,
    },
    Cancelling,
    /// The run has `speaker_lines` and its chunks are done.
    FindingSpeakers,
    SpeakersFound {
        speakers: u32,
        turns: u32,
    },
    /// The diarizer failed: the transcript keeps no lines by speaker.
    SpeakersNotFound {
        error: String,
    },
    FinalizingTranscript,
    EngineWarning(EngineWarning),
}

/// What the engine noticed about a chunk's transcript.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineWarning {
    /// The model wrote nothing for a chunk long enough to hold words, in
    /// which the speech detector heard speech. `details` says how much
    /// audio, for the log.
    SuspiciousTranscript { details: String },
    /// The engine cut short the chunk's transcript, then that of one of
    /// its halves: the run keeps what the engine had written of the half
    /// before it began to repeat itself. `details` says how much audio,
    /// for the log.
    PartialTranscript { details: String },
}

impl fmt::Display for EngineWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SuspiciousTranscript { details } => {
                write!(f, "suspicious transcript for this chunk ({details})")
            }
            Self::PartialTranscript { details } => {
                write!(f, "partial transcript for this chunk ({details})")
            }
        }
    }
}

impl TranscriptionEvent {
    pub fn level(&self) -> LogLevel {
        match self {
            Self::ChunkFailed { .. } => LogLevel::Error,
            Self::EngineWarning(_) | Self::SpeakersNotFound { .. } => LogLevel::Warn,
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
            Self::OldRunArchived { dir } => write!(f, "old run archived in {}", dir.display()),
            Self::TranscribingChunk { number, total } => {
                write!(f, "transcribing chunk {number}/{total}")
            }
            Self::ChunkWithoutSpeech {
                number,
                total,
                audio_s,
            } => write!(
                f,
                "chunk {number}/{total} has no speech ({audio_s:.1} s of audio): skipped"
            ),
            Self::ChunkFailed {
                number,
                total,
                error,
            } => write!(f, "chunk {number}/{total} failed: {error}"),
            Self::Cancelling => write!(f, "cancelling"),
            Self::FindingSpeakers => write!(f, "finding speakers"),
            Self::SpeakersFound { speakers, turns } => {
                write!(f, "speakers found: {speakers}, in {turns} turns")
            }
            Self::SpeakersNotFound { error } => {
                write!(
                    f,
                    "speakers not found, the transcript has no lines by speaker: {error}"
                )
            }
            Self::FinalizingTranscript => write!(f, "finalizing transcript"),
            Self::EngineWarning(warning) => write!(f, "engine warning: {warning}"),
        }
    }
}
