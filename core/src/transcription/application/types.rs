use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;

use crate::shared::kernel::error::AppError;
use crate::transcription::domain::TranscriptionOptions;
use crate::transcription::domain::{
    CatalogItem, Transcript, TranscriptionEvent, TranscriptionModel,
};

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptionProgress {
    pub done_chunks: u32,
    pub total_chunks: u32,
    pub percent: u8,
}

/// How far a download or a folder check has gone, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelProgress {
    pub done_bytes: u64,
    pub total_bytes: u64,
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
    /// A model job: a model being downloaded.
    Downloading {
        model: TranscriptionModel,
    },
    /// A model job: a folder being checked for the model's files.
    Scanning {
        dir: PathBuf,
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
pub type OnModelProgress = Arc<dyn Fn(ModelProgress) + Send + Sync + 'static>;
/// Called once the job is over, with the run's checkpoint path.
pub type OnTranscriptionFinished = Arc<dyn Fn(TranscriptionState, PathBuf) + Send + Sync + 'static>;
pub type OnTranscriptionEvent = Arc<dyn Fn(TranscriptionEvent) + Send + Sync + 'static>;
/// Called as a chunk ends, with its index, status and text. A failed chunk's
/// error ends the job, which reports it.
pub type OnTranscriptionChunk =
    Arc<dyn Fn(u32, crate::transcription::domain::ChunkStatus, String) + Send + Sync + 'static>;

pub struct StartTranscriptionRequest {
    pub wav_path: PathBuf,
    /// What the new run is transcribed with.
    pub options: TranscriptionOptions,
    pub on_started: Option<OnTranscriptionStarted>,
    pub on_progress: Option<OnTranscriptionProgress>,
    /// Whether the job may download the model and the speech detector it
    /// needs and lacks; without that consent it fails before starting, with
    /// the `ModelError` that names what is missing.
    pub allow_model_download: bool,
    pub on_model_download: Option<OnModelProgress>,
    pub on_event: Option<OnTranscriptionEvent>,
    pub on_chunk: Option<OnTranscriptionChunk>,
    pub on_finished: Option<OnTranscriptionFinished>,
}

pub struct ResumeTranscriptionRequest {
    pub run_state_path: PathBuf,
    pub on_started: Option<OnTranscriptionStarted>,
    pub on_progress: Option<OnTranscriptionProgress>,
    /// Whether the job may download the model and the speech detector it
    /// needs and lacks; without that consent it fails before starting, with
    /// the `ModelError` that names what is missing.
    pub allow_model_download: bool,
    pub on_model_download: Option<OnModelProgress>,
    pub on_event: Option<OnTranscriptionEvent>,
    pub on_chunk: Option<OnTranscriptionChunk>,
    pub on_finished: Option<OnTranscriptionFinished>,
}

/// A job on the model's files instead of a recording's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelJob {
    /// Downloads the files a run with the model needs and that are not on
    /// the computer: the model's and the speech detector's.
    Download(TranscriptionModel),
    /// Looks for the catalog files in a folder and its subfolders, and
    /// remembers the ones found.
    Scan(PathBuf),
}

#[derive(Debug, Clone)]
pub enum ModelJobOutcome {
    Downloaded(TranscriptionModel),
    /// The catalog files the folder holds; none when it holds none.
    Found(Vec<CatalogItem>),
    Cancelled,
    Failed(Arc<AppError>),
}

pub type OnModelJobFinished = Arc<dyn Fn(ModelJobOutcome) + Send + Sync + 'static>;

pub struct ModelJobRequest {
    pub job: ModelJob,
    pub on_progress: Option<OnModelProgress>,
    pub on_finished: Option<OnModelJobFinished>,
}

/// A model and whether it is on the computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelStatus {
    pub model: TranscriptionModel,
    pub total_bytes: u64,
    pub present: bool,
}
