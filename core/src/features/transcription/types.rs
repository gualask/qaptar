use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;

use crate::features::transcription::domain::{
    Transcript, TranscriptionOptions, TranscriptionOptionsPatch,
};
use crate::features::transcription::ports::ModelDownloadProgress;
use crate::shared::kernel::logging::LogLevel;

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptionProgress {
    pub done_chunks: u32,
    pub total_chunks: u32,
    pub percent: u8,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(tag = "type")]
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
        message: String,
    },
}

pub type OnTranscriptionStarted = Arc<dyn Fn(PathBuf) + Send + Sync + 'static>;
pub type OnTranscriptionProgress = Arc<dyn Fn(TranscriptionProgress) + Send + Sync + 'static>;
pub type OnModelDownloadProgress = Arc<dyn Fn(ModelDownloadProgress) + Send + Sync + 'static>;
pub type OnTranscriptionFinished =
    Arc<dyn Fn(TranscriptionState, Option<PathBuf>) + Send + Sync + 'static>;
pub type OnTranscriptionLog = Arc<dyn Fn(LogLevel, String, Option<String>) + Send + Sync + 'static>;
pub type OnTranscriptionChunk = Arc<
    dyn Fn(u32, crate::features::transcription::domain::ChunkStatus, String, Option<String>)
        + Send
        + Sync
        + 'static,
>;

pub struct StartTranscriptionRequest {
    pub wav_path: PathBuf,
    pub run_state_path: PathBuf,
    pub options: TranscriptionOptions,
    pub chunk_len_s: f32,
    pub overlap_s: f32,
    pub on_started: Option<OnTranscriptionStarted>,
    pub on_progress: Option<OnTranscriptionProgress>,
    pub on_model_download: Option<OnModelDownloadProgress>,
    pub on_log: Option<OnTranscriptionLog>,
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
    pub on_log: Option<OnTranscriptionLog>,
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
    pub on_log: Option<OnTranscriptionLog>,
    pub on_chunk: Option<OnTranscriptionChunk>,
    pub on_finished: Option<OnTranscriptionFinished>,
}
