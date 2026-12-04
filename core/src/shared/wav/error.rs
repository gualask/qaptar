use std::io;

use crate::shared::audio::SampleFormat;

#[derive(Debug, thiserror::Error)]
pub enum WavError {
    #[error("io error: {0}")]
    Io(#[source] io::Error),
    #[error("invalid wav spec: {0}")]
    InvalidSpec(&'static str),
    #[error("invalid wav: {0}")]
    InvalidWav(&'static str),
    #[error("data chunk not found")]
    DataChunkNotFound,
    #[error("file too large")]
    FileTooLarge,
    #[error("wrong sample format (expected {expected:?}, got {got:?})")]
    WrongSampleFormat {
        expected: SampleFormat,
        got: SampleFormat,
    },
    #[error("already finalized")]
    AlreadyFinalized,
}

impl From<io::Error> for WavError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

pub type Result<T> = std::result::Result<T, WavError>;
