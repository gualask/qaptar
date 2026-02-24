use serde::{Deserialize, Serialize};

use crate::features::transcription::domain::ChunkStatus;
use crate::shared::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptionRunChunkItem {
    pub chunk_index: u32,
    pub status: ChunkStatus,
    pub text: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptionRunChunksResponse {
    pub wav_path: String,
    pub total_chunks: u32,
    pub done_chunks: u32,
    pub pending_chunks: u32,
    pub error_chunks: u32,
    pub chunks: Vec<TranscriptionRunChunkItem>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TranscriptionRunChunksArgs {
    pub run_state_path: String,
}

#[tauri::command]
pub fn transcription_get_run_chunks(
    args: TranscriptionRunChunksArgs,
) -> std::result::Result<TranscriptionRunChunksResponse, String> {
    let path = std::path::PathBuf::from(args.run_state_path);
    load_chunks(&path).map_err(|e| e.to_string())
}

fn load_chunks(path: &std::path::Path) -> AppResult<TranscriptionRunChunksResponse> {
    if !path.is_file() {
        return Err(AppError::invalid_input("run state not found"));
    }
    let state = crate::features::transcription::usecases::load_run_state(path)?;

    let mut done_chunks: u32 = 0;
    let mut pending_chunks: u32 = 0;
    let mut error_chunks: u32 = 0;

    let chunks = state
        .chunks
        .into_iter()
        .map(|chunk| {
            match chunk.status {
                ChunkStatus::Done => done_chunks = done_chunks.saturating_add(1),
                ChunkStatus::Pending => pending_chunks = pending_chunks.saturating_add(1),
                ChunkStatus::Error => error_chunks = error_chunks.saturating_add(1),
            }
            TranscriptionRunChunkItem {
                chunk_index: chunk.index,
                status: chunk.status,
                text: chunk.result.map(|result| result.text).unwrap_or_default(),
                error: chunk.error,
            }
        })
        .collect::<Vec<_>>();

    let total_chunks = u32::try_from(chunks.len()).unwrap_or(u32::MAX);
    Ok(TranscriptionRunChunksResponse {
        wav_path: state.wav.path,
        total_chunks,
        done_chunks,
        pending_chunks,
        error_chunks,
        chunks,
    })
}
