use std::path::PathBuf;

use crate::transcription::domain::TranscriptionModel;

/// The transcription failures the user is told about by name. The text here
/// is English, for logs; the shell writes its own.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("wav_path is not a file: {}", .0.display())]
    WavMissing(PathBuf),
    #[error("wav file changed since the run started ({0} mismatch)")]
    WavChanged(&'static str),
    #[error("invalid run state json: {0}")]
    CheckpointInvalid(String),
    #[error("unsupported run state schema version: {0}")]
    CheckpointVersion(u32),
    #[error("the checkpoint belongs to another WAV")]
    CheckpointOfAnotherWav,
    #[error("the run does not belong to this profile")]
    RunNotInProfile,
    #[error("no profile folder to keep the runs in")]
    NoProfile,
}

/// Why the model a job needs is not ready.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    /// Not on the computer, and the user has not agreed to download it.
    #[error("the {0:?} model is not on the computer")]
    Missing(TranscriptionModel),
    /// The model is on the computer, the speech detector that runs beside
    /// it is not, and the user has not agreed to download it.
    #[error("the speech detector is not on the computer")]
    MissingSpeechDetector,
    #[error("download failed: {0}")]
    Download(String),
}
