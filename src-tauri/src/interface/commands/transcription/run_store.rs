use serde::{Deserialize, Serialize};
use tauri::Manager;

use crate::features::transcription::domain::ChunkStatus;
use crate::shared::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptionRunListItem {
    pub run_state_path: String,
    pub wav_path: String,
    pub created_unix_ms: u64,
    pub file_modified_unix_ms: u64,
    pub model_repo_id: Option<String>,
    pub model_revision: Option<String>,
    pub language: Option<String>,
    pub return_timestamps: bool,
    pub total_chunks: u32,
    pub done_chunks: u32,
    pub pending_chunks: u32,
    pub error_chunks: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptionRunListResponse {
    pub items: Vec<TranscriptionRunListItem>,
    pub skipped_corrupted: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TranscriptionListRunsArgs {
    pub query: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TranscriptionDeleteRunArgs {
    pub run_state_path: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TranscriptionCleanOldRunsArgs {
    pub keep: Option<u32>,
}

#[tauri::command]
pub fn transcription_list_runs(
    app: tauri::AppHandle,
    args: TranscriptionListRunsArgs,
) -> std::result::Result<TranscriptionRunListResponse, String> {
    let runs_dir = transcription_runs_dir(&app)?;

    list_runs_in_dir(
        &runs_dir,
        args.query.as_deref(),
        args.limit.unwrap_or(8).min(50),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn transcription_delete_run(
    app: tauri::AppHandle,
    args: TranscriptionDeleteRunArgs,
) -> std::result::Result<(), String> {
    let runs_dir = transcription_runs_dir(&app)?;
    let run_path = std::path::PathBuf::from(args.run_state_path);

    let run_path = canonicalize_existing_file(&run_path)?;
    let runs_dir = canonicalize_existing_dir_or_self(&runs_dir)?;
    if !run_path.starts_with(&runs_dir) {
        return Err("refusing to delete run outside app_config_dir/transcriptions".to_string());
    }

    delete_run_files(&run_path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn transcription_clean_old_runs(
    app: tauri::AppHandle,
    args: TranscriptionCleanOldRunsArgs,
) -> std::result::Result<u32, String> {
    let runs_dir = transcription_runs_dir(&app)?;
    let keep = args.keep.unwrap_or(8).min(50);

    clean_old_runs_in_dir(&runs_dir, keep).map_err(|e| e.to_string())
}

fn transcription_runs_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("app_config_dir failed: {e:?}"))?;
    Ok(config_dir.join("transcriptions"))
}

fn list_runs_in_dir(
    runs_dir: &std::path::Path,
    query: Option<&str>,
    limit: u32,
) -> AppResult<TranscriptionRunListResponse> {
    if limit == 0 {
        return Ok(TranscriptionRunListResponse {
            items: Vec::new(),
            skipped_corrupted: 0,
        });
    }
    if !runs_dir.exists() {
        return Ok(TranscriptionRunListResponse {
            items: Vec::new(),
            skipped_corrupted: 0,
        });
    }

    let query = query
        .map(|q| q.trim().to_lowercase())
        .filter(|q| !q.is_empty());

    let entries = read_run_state_entries_sorted(runs_dir)?;

    let mut out: Vec<TranscriptionRunListItem> = Vec::new();
    let mut skipped_corrupted: u32 = 0;
    let want = limit as usize;

    for (path, modified_ms) in entries {
        if out.len() >= want {
            break;
        }

        let state = match crate::features::transcription::usecases::load_run_state(&path) {
            Ok(s) => s,
            Err(_) => {
                skipped_corrupted = skipped_corrupted.saturating_add(1);
                continue;
            }
        };

        if let Some(q) = query.as_ref() {
            if !matches_query(&state, q) {
                continue;
            }
        }

        out.push(map_run_list_item(&path, modified_ms, state));
    }

    Ok(TranscriptionRunListResponse {
        items: out,
        skipped_corrupted,
    })
}

fn matches_query(
    state: &crate::features::transcription::domain::TranscriptionRunState,
    query: &str,
) -> bool {
    let q = query.to_lowercase();
    let wav_path = state.wav.path.to_lowercase();
    let model_repo_id = state.base_options.model.repo_id.to_lowercase();
    wav_path.contains(&q) || model_repo_id.contains(&q)
}

fn summarize_chunk_counts(
    chunks: &[crate::features::transcription::domain::ChunkRunState],
) -> (u32, u32, u32, u32) {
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

fn map_run_list_item(
    path: &std::path::Path,
    modified_ms: u64,
    state: crate::features::transcription::domain::TranscriptionRunState,
) -> TranscriptionRunListItem {
    let (total, done, pending, error) = summarize_chunk_counts(&state.chunks);
    TranscriptionRunListItem {
        run_state_path: path.display().to_string(),
        wav_path: state.wav.path,
        created_unix_ms: state.created_unix_ms,
        file_modified_unix_ms: modified_ms,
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

fn clean_old_runs_in_dir(runs_dir: &std::path::Path, keep: u32) -> AppResult<u32> {
    if !runs_dir.exists() {
        return Ok(0);
    }

    let entries = read_run_state_entries_sorted(runs_dir)?;

    let keep = keep as usize;
    let mut deleted: u32 = 0;
    for (i, (path, _)) in entries.into_iter().enumerate() {
        if i < keep {
            continue;
        }
        delete_run_files(&path)?;
        deleted = deleted.saturating_add(1);
    }
    Ok(deleted)
}

fn read_run_state_entries_sorted(
    runs_dir: &std::path::Path,
) -> AppResult<Vec<(std::path::PathBuf, u64)>> {
    let mut entries: Vec<(std::path::PathBuf, u64)> = Vec::new();

    for entry in
        std::fs::read_dir(runs_dir).map_err(|e| AppError::io_path("read runs dir", runs_dir, e))?
    {
        let entry = entry.map_err(|e| AppError::io("read runs dir entry", e))?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        entries.push((path, modified_ms));
    }

    entries.sort_by(|a, b| b.1.cmp(&a.1));
    Ok(entries)
}

fn delete_run_files(run_state_path: &std::path::Path) -> AppResult<()> {
    if run_state_path.exists() {
        std::fs::remove_file(run_state_path)
            .map_err(|e| AppError::io_path("delete run state", run_state_path, e))?;
    }

    let final_txt = run_state_path.with_extension("final.txt");
    if final_txt.exists() {
        let _ = std::fs::remove_file(&final_txt);
    }
    Ok(())
}

fn canonicalize_existing_file(path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    if !path.is_file() {
        return Err("run state not found".to_string());
    }
    std::fs::canonicalize(path).map_err(|e| format!("canonicalize failed: {e}"))
}

fn canonicalize_existing_dir_or_self(path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    if path.exists() {
        std::fs::canonicalize(path).map_err(|e| format!("canonicalize failed: {e}"))
    } else {
        Ok(path.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_state(
        wav_path: &str,
        repo_id: &str,
        statuses: &[ChunkStatus],
    ) -> crate::features::transcription::domain::TranscriptionRunState {
        let base_options = crate::features::transcription::domain::TranscriptionOptions {
            model: crate::features::transcription::domain::ModelRef {
                repo_id: repo_id.to_string(),
                revision: Some("main".to_string()),
            },
            language: Some("it".to_string()),
            return_timestamps: true,
            max_new_tokens: 256,
        };
        let chunks = statuses
            .iter()
            .enumerate()
            .map(|(i, status)| crate::features::transcription::domain::ChunkRunState {
                index: i as u32,
                start_sample: 0,
                len_samples: 1600,
                status: *status,
                options_override: crate::features::transcription::domain::TranscriptionOptionsPatch::default(),
                options_used: base_options.clone(),
                result: None,
                error: None,
            })
            .collect();

        crate::features::transcription::domain::TranscriptionRunState {
            schema_version: 1,
            created_unix_ms: 123,
            wav: crate::features::transcription::domain::TranscriptionRunWavRef {
                path: wav_path.to_string(),
                size_bytes: 999,
                modified_unix_ms: 888,
            },
            chunking: crate::features::transcription::domain::TranscriptionRunChunking {
                sample_rate_hz: 16_000,
                chunk_len_s: 30.0,
                overlap_s: 3.0,
            },
            base_options,
            chunks,
        }
    }

    #[test]
    fn matches_query_checks_wav_and_model() {
        let state = build_state(
            "C:\\audio\\meeting.wav",
            "onnx-community/whisper-tiny-ONNX",
            &[ChunkStatus::Pending],
        );
        assert!(matches_query(&state, "meeting"));
        assert!(matches_query(&state, "whisper-tiny"));
        assert!(!matches_query(&state, "not-found"));
    }

    #[test]
    fn summarize_chunk_counts_returns_expected_totals() {
        let state = build_state(
            "C:\\audio\\meeting.wav",
            "onnx-community/whisper-tiny-ONNX",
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
            "onnx-community/whisper-tiny-ONNX",
            &[ChunkStatus::Done, ChunkStatus::Pending],
        );
        let item = map_run_list_item(std::path::Path::new("C:\\runs\\state.json"), 456, state);
        assert_eq!(item.run_state_path, "C:\\runs\\state.json");
        assert_eq!(item.file_modified_unix_ms, 456);
        assert_eq!(
            item.model_repo_id.as_deref(),
            Some("onnx-community/whisper-tiny-ONNX")
        );
        assert_eq!(item.language.as_deref(), Some("it"));
        assert!(item.return_timestamps);
        assert_eq!(item.total_chunks, 2);
        assert_eq!(item.done_chunks, 1);
        assert_eq!(item.pending_chunks, 1);
        assert_eq!(item.error_chunks, 0);
    }
}
