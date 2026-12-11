use std::path::PathBuf;

use crate::transcription::domain::CatalogItem;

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

/// Why the files a job needs are not ready.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    /// A file the run needs is not on the computer, and the user has not
    /// agreed to download it: the first missing of the run's files, the
    /// model's first.
    #[error("the {0:?} file is not on the computer")]
    Missing(CatalogItem),
    #[error("download failed: {0}")]
    Download(String),
}
