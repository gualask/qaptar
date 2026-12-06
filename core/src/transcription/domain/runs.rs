use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::shared::kernel::error::AppError;

use super::{ChunkRunState, ChunkStatus, RunError, TranscriptionRunState};

/// Runs kept by "clean old runs"; older ones are deleted.
pub const KEEP_RECENT_RUNS: u32 = 8;

/// The most runs listed at once, newest first.
pub const RUN_LIST_LIMIT: u32 = 50;

/// The transcript written next to a run's checkpoint once every chunk is done.
pub fn final_text_path(run_state_path: &Path) -> PathBuf {
    run_state_path.with_extension("final.txt")
}

/// Whether a checkpoint that failed to load can be archived and the run
/// started again: it is missing, unreadable or not a valid checkpoint, as
/// opposed to a permission or disk failure that a restart would not fix.
pub fn checkpoint_is_recoverable(error: &AppError) -> bool {
    use std::io::ErrorKind::{InvalidData, NotFound};
    matches!(
        error.rule::<RunError>(),
        Some(RunError::CheckpointInvalid(_) | RunError::CheckpointVersion(_))
    ) || matches!(error, AppError::InvalidInput { .. })
        || matches!(
            error,
            AppError::IoPath { source, .. } if matches!(source.kind(), InvalidData | NotFound)
        )
}

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptionRunListItem {
    pub run_state_path: String,
    pub wav_path: String,
    pub model_repo_id: Option<String>,
    pub model_revision: Option<String>,
    pub language: Option<String>,
    pub return_timestamps: bool,
    pub total_chunks: u32,
    pub done_chunks: u32,
    pub pending_chunks: u32,
    pub error_chunks: u32,
}

impl TranscriptionRunListItem {
    pub fn from_state(run_state_path: &Path, state: TranscriptionRunState) -> Self {
        let (total, done, pending, error) = summarize_chunk_counts(&state.chunks);
        Self {
            run_state_path: run_state_path.display().to_string(),
            wav_path: state.wav.path,
            model_repo_id: Some(state.base_options.model.repo_id),
            model_revision: state.base_options.model.revision,
            language: state.base_options.language,
            return_timestamps: state.base_options.return_timestamps,
            total_chunks: total,
            done_chunks: done,
            pending_chunks: pending,
            error_chunks: error,
        }
    }
}

fn summarize_chunk_counts(chunks: &[ChunkRunState]) -> (u32, u32, u32, u32) {
    let mut done: u32 = 0;
    let mut pending: u32 = 0;
    let mut error: u32 = 0;
    for c in chunks {
        match c.status {
            ChunkStatus::Done => done = done.saturating_add(1),
            ChunkStatus::Pending => pending = pending.saturating_add(1),
            ChunkStatus::Error => error = error.saturating_add(1),
        }
    }
    let total = u32::try_from(chunks.len()).unwrap_or(u32::MAX);
    (total, done, pending, error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_missing_or_invalid_checkpoints_are_recoverable() {
        use std::io::{Error, ErrorKind};
        let io = |kind| AppError::io_path("read run state", "run.json", Error::from(kind));
        assert!(checkpoint_is_recoverable(&AppError::invalid_input(
            "bad json"
        )));
        assert!(checkpoint_is_recoverable(&io(ErrorKind::NotFound)));
        assert!(checkpoint_is_recoverable(&io(ErrorKind::InvalidData)));
        assert!(!checkpoint_is_recoverable(&io(ErrorKind::PermissionDenied)));
    }

    #[test]
    fn final_text_sits_next_to_the_checkpoint() {
        assert_eq!(
            final_text_path(Path::new("runs/meeting.abc.json")),
            PathBuf::from("runs/meeting.abc.final.txt")
        );
    }

    fn build_state(
        wav_path: &str,
        repo_id: &str,
        statuses: &[ChunkStatus],
    ) -> crate::transcription::domain::TranscriptionRunState {
        let base_options = crate::transcription::domain::TranscriptionOptions {
            model: crate::transcription::domain::ModelRef {
                repo_id: repo_id.to_string(),
                revision: Some("main".to_string()),
            },
            language: Some("it".to_string()),
            return_timestamps: true,
            max_new_tokens: 256,
            cpu_threads: 0,
            filters: Default::default(),
            parakeet_tdt: Default::default(),
        };
        let chunks = statuses
            .iter()
            .enumerate()
            .map(|(i, status)| crate::transcription::domain::ChunkRunState {
                index: i as u32,
                start_sample: 0,
                len_samples: 1600,
                status: *status,
                options_override: crate::transcription::domain::TranscriptionOptionsPatch::default(
                ),
                options_used: base_options.clone(),
                result: None,
                error: None,
            })
            .collect();

        crate::transcription::domain::TranscriptionRunState {
            schema_version: 1,
            created_unix_ms: 123,
            wav: crate::transcription::domain::TranscriptionRunWavRef {
                path: wav_path.to_string(),
                size_bytes: 999,
                modified_unix_ms: 888,
            },
            chunking: crate::transcription::domain::TranscriptionRunChunking {
                sample_rate_hz: 16_000,
                chunk_len_s: 30.0,
                overlap_s: 3.0,
            },
            base_options,
            chunks,
        }
    }

    #[test]
    fn summarize_chunk_counts_returns_expected_totals() {
        let state = build_state(
            "C:\\audio\\meeting.wav",
            "istupakov/parakeet-tdt-0.6b-v3-onnx",
            &[
                ChunkStatus::Pending,
                ChunkStatus::Done,
                ChunkStatus::Error,
                ChunkStatus::Done,
            ],
        );
        let (total, done, pending, error) = summarize_chunk_counts(&state.chunks);
        assert_eq!(total, 4);
        assert_eq!(done, 2);
        assert_eq!(pending, 1);
        assert_eq!(error, 1);
    }

    #[test]
    fn map_run_list_item_maps_typed_fields() {
        let state = build_state(
            "C:\\audio\\meeting.wav",
            "istupakov/parakeet-tdt-0.6b-v3-onnx",
            &[ChunkStatus::Done, ChunkStatus::Pending],
        );
        let item = TranscriptionRunListItem::from_state(Path::new("C:\\runs\\state.json"), state);
        assert_eq!(item.run_state_path, "C:\\runs\\state.json");
        assert_eq!(
            item.model_repo_id.as_deref(),
            Some("istupakov/parakeet-tdt-0.6b-v3-onnx")
        );
        assert_eq!(item.language.as_deref(), Some("it"));
        assert!(item.return_timestamps);
        assert_eq!(item.total_chunks, 2);
        assert_eq!(item.done_chunks, 1);
        assert_eq!(item.pending_chunks, 1);
        assert_eq!(item.error_chunks, 0);
    }
}
