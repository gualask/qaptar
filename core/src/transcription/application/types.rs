use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;

use crate::shared::kernel::error::AppError;
use crate::transcription::application::ports::ModelDownloadProgress;
use crate::transcription::application::preferences::TranscriptionDefaults;
use crate::transcription::domain::{Transcript, TranscriptionEvent, TranscriptionOptionsPatch};

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptionProgress {
    pub done_chunks: u32,
    pub total_chunks: u32,
    pub percent: u8,
}

#[derive(Debug, Clone, Default)]
pub enum TranscriptionState {
    #[default]
    Idle,
    Running {
        wav_path: String,
        progress: TranscriptionProgress,
        cancel_requested: bool,
    },
    Completed {
        wav_path: String,
        transcript: Transcript,
    },
    Cancelled {
        wav_path: String,
    },
    Error {
        wav_path: Option<String>,
        error: Arc<AppError>,
    },
}

#[derive(Debug)]
pub enum StartOutcome {
    Started {
        run_state_path: PathBuf,
    },
    /// The WAV already has a run; nothing was started.
    Existing {
        run_state_path: PathBuf,
    },
}

#[derive(Debug)]
pub enum RestartOutcome {
    /// The checkpoint loads: nothing to restart.
    Intact,
    /// The broken files went to `archive` and a new run started.
    Restarted { archive: PathBuf },
}

pub type OnTranscriptionStarted = Arc<dyn Fn(PathBuf) + Send + Sync + 'static>;
pub type OnTranscriptionProgress = Arc<dyn Fn(TranscriptionProgress) + Send + Sync + 'static>;
pub type OnModelDownloadProgress = Arc<dyn Fn(ModelDownloadProgress) + Send + Sync + 'static>;
/// Called once the job is over, with the run's checkpoint path.
pub type OnTranscriptionFinished = Arc<dyn Fn(TranscriptionState, PathBuf) + Send + Sync + 'static>;
pub type OnTranscriptionEvent = Arc<dyn Fn(TranscriptionEvent) + Send + Sync + 'static>;
pub type OnTranscriptionChunk = Arc<
    dyn Fn(u32, crate::transcription::domain::ChunkStatus, String, Option<String>)
        + Send
        + Sync
        + 'static,
>;

pub struct StartTranscriptionRequest {
    pub wav_path: PathBuf,
    /// The options and chunking a new run starts with.
    pub defaults: TranscriptionDefaults,
    pub on_started: Option<OnTranscriptionStarted>,
    pub on_progress: Option<OnTranscriptionProgress>,
    pub on_model_download: Option<OnModelDownloadProgress>,
    pub on_event: Option<OnTranscriptionEvent>,
    pub on_chunk: Option<OnTranscriptionChunk>,
    pub on_finished: Option<OnTranscriptionFinished>,
}

pub struct ResumeTranscriptionRequest {
    pub run_state_path: PathBuf,
    pub overrides: TranscriptionOptionsPatch,
    pub start_from_chunk: Option<u32>,
    pub on_started: Option<OnTranscriptionStarted>,
    pub on_progress: Option<OnTranscriptionProgress>,
    pub on_model_download: Option<OnModelDownloadProgress>,
    pub on_event: Option<OnTranscriptionEvent>,
    pub on_chunk: Option<OnTranscriptionChunk>,
    pub on_finished: Option<OnTranscriptionFinished>,
}

pub struct RedoChunkTranscriptionRequest {
    pub run_state_path: PathBuf,
    pub chunk_index: u32,
    pub overrides: TranscriptionOptionsPatch,
    pub on_started: Option<OnTranscriptionStarted>,
    pub on_progress: Option<OnTranscriptionProgress>,
    pub on_model_download: Option<OnModelDownloadProgress>,
    pub on_event: Option<OnTranscriptionEvent>,
    pub on_chunk: Option<OnTranscriptionChunk>,
    pub on_finished: Option<OnTranscriptionFinished>,
}
