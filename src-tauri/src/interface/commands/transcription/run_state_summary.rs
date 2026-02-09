use serde::{Deserialize, Serialize};

use crate::features::transcription::domain::ChunkStatus;
use crate::shared::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptionChunkSummary {
    pub index: u32,
    pub status: ChunkStatus,
    pub has_result: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptionRunStateSummary {
    pub wav_path: String,
    pub schema_version: u32,
    pub created_unix_ms: u64,
    pub total_chunks: u32,
    pub done_chunks: u32,
    pub error_chunks: u32,
    pub pending_chunks: u32,
    pub chunks: Vec<TranscriptionChunkSummary>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TranscriptionRunStateSummaryArgs {
    pub run_state_path: String,
}

#[tauri::command]
pub fn transcription_get_run_state_summary(
    args: TranscriptionRunStateSummaryArgs,
) -> std::result::Result<TranscriptionRunStateSummary, String> {
    let path = std::path::PathBuf::from(args.run_state_path);
    load_summary(&path).map_err(|e| e.to_string())
}

fn load_summary(path: &std::path::Path) -> AppResult<TranscriptionRunStateSummary> {
    if !path.is_file() {
        return Err(AppError::invalid_input("run state not found"));
    }
    let state = crate::features::transcription::usecases::load_run_state(path)?;

    let mut done_chunks: u32 = 0;
    let mut error_chunks: u32 = 0;
    let mut pending_chunks: u32 = 0;

    let chunks: Vec<TranscriptionChunkSummary> = state
        .chunks
        .iter()
        .map(|c| {
            match c.status {
                ChunkStatus::Done => done_chunks = done_chunks.saturating_add(1),
                ChunkStatus::Error => error_chunks = error_chunks.saturating_add(1),
                ChunkStatus::Pending => pending_chunks = pending_chunks.saturating_add(1),
            }
            TranscriptionChunkSummary {
                index: c.index,
                status: c.status,
                has_result: c.result.is_some(),
                error: c.error.clone(),
            }
        })
        .collect();

    let total_chunks = u32::try_from(chunks.len()).unwrap_or(u32::MAX);
    Ok(TranscriptionRunStateSummary {
        wav_path: state.wav.path,
        schema_version: state.schema_version,
        created_unix_ms: state.created_unix_ms,
        total_chunks,
        done_chunks,
        error_chunks,
        pending_chunks,
        chunks,
    })
}

