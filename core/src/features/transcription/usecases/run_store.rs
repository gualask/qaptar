use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::features::transcription::domain::ChunkStatus;
use crate::shared::kernel::error::{AppError, AppResult};

use super::run_state::{bak_sibling_path, tmp_sibling_path};
use super::{load_run_state, recover_orphan_bak_files_in_dir};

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

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptionRunListResponse {
    pub items: Vec<TranscriptionRunListItem>,
    pub skipped_corrupted: u32,
}

pub fn list_runs_in_dir(
    runs_dir: &std::path::Path,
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

    recover_orphan_bak_files_in_dir(runs_dir);
    let entries = read_run_state_entries_sorted(runs_dir)?;

    let mut out: Vec<TranscriptionRunListItem> = Vec::new();
    let mut skipped_corrupted: u32 = 0;
    let want = limit as usize;

    for (path, _) in entries {
        if out.len() >= want {
            break;
        }

        let state = match load_run_state(&path) {
            Ok(s) => s,
            Err(_) => {
                skipped_corrupted = skipped_corrupted.saturating_add(1);
                continue;
            }
        };

        out.push(map_run_list_item(&path, state));
    }

    Ok(TranscriptionRunListResponse {
        items: out,
        skipped_corrupted,
    })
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
    state: crate::features::transcription::domain::TranscriptionRunState,
) -> TranscriptionRunListItem {
    let (total, done, pending, error) = summarize_chunk_counts(&state.chunks);
    TranscriptionRunListItem {
        run_state_path: path.display().to_string(),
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

pub fn clean_old_runs_in_dir(runs_dir: &std::path::Path, keep: u32) -> AppResult<u32> {
    if !runs_dir.exists() {
        return Ok(0);
    }

    recover_orphan_bak_files_in_dir(runs_dir);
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

    entries.sort_by_key(|b| std::cmp::Reverse(b.1));
    Ok(entries)
}

fn run_files(run_state_path: &Path) -> [PathBuf; 6] {
    let final_txt = run_state_path.with_extension("final.txt");
    // Keep the checkpoint available for retry until its result and recovery files are gone.
    [
        bak_sibling_path(run_state_path),
        tmp_sibling_path(run_state_path),
        bak_sibling_path(&final_txt),
        tmp_sibling_path(&final_txt),
        final_txt,
        run_state_path.to_path_buf(),
    ]
}

pub fn archive_run_files(run_state_path: &Path) -> AppResult<PathBuf> {
    let runs_dir = run_state_path
        .parent()
        .ok_or_else(|| AppError::invalid_input("invalid run_state_path"))?;
    let recovery_dir = runs_dir.join("recovery");
    let archive = recovery_dir.join(format!(
        "{}-{}",
        crate::shared::kernel::logging::now_ms(),
        std::process::id()
    ));
    std::fs::create_dir_all(&recovery_dir)
        .map_err(|error| AppError::io_path("create recovery directory", &recovery_dir, error))?;
    std::fs::create_dir(&archive)
        .map_err(|error| AppError::io_path("create run archive", &archive, error))?;

    // Keep the active files in place until the entire archive has been written.
    for path in run_files(run_state_path) {
        let filename = path
            .file_name()
            .ok_or_else(|| AppError::invalid_input("invalid run filename"))?;
        let target = archive.join(filename);
        match std::fs::copy(&path, &target) {
            Ok(_) => std::fs::File::open(&target)
                .and_then(|file| file.sync_all())
                .map_err(|error| AppError::io_path("sync archived run file", &target, error))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(AppError::io_path("archive run file", path, error)),
        }
    }
    delete_run_files(run_state_path)?;
    Ok(archive)
}

pub fn delete_run_files(run_state_path: &Path) -> AppResult<()> {
    for path in run_files(run_state_path) {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(AppError::io_path("delete run file", path, error)),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archiving_preserves_run_files_and_leaves_the_wav_in_place() {
        let dir = std::env::temp_dir().join(format!(
            "qaptar-archive-run-{}-{}",
            std::process::id(),
            crate::shared::kernel::logging::now_ms()
        ));
        std::fs::create_dir(&dir).unwrap();
        let state = dir.join("meeting.json");
        let text = state.with_extension("final.txt");
        let partial = tmp_sibling_path(&state);
        let wav = dir.join("meeting.wav");
        let files = [
            (&state, "invalid checkpoint"),
            (&text, "previous transcript"),
            (&partial, "partial checkpoint"),
        ];
        for (path, contents) in files {
            std::fs::write(path, contents).unwrap();
        }
        std::fs::write(&wav, "audio").unwrap();

        let archived = archive_run_files(&state).unwrap();
        assert_eq!(archived.parent(), Some(dir.join("recovery").as_path()));
        for (path, contents) in files {
            assert!(!path.exists());
            assert_eq!(
                std::fs::read_to_string(archived.join(path.file_name().unwrap())).unwrap(),
                contents
            );
        }
        assert_eq!(std::fs::read_to_string(wav).unwrap(), "audio");
        assert!(list_runs_in_dir(&dir, 10).unwrap().items.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn deleting_run_also_removes_its_recovery_files() {
        let dir = std::env::temp_dir().join(format!(
            "qaptar-delete-run-{}-{}",
            std::process::id(),
            crate::shared::kernel::logging::now_ms()
        ));
        std::fs::create_dir(&dir).unwrap();
        let state = dir.join("meeting.json");
        let text = state.with_extension("final.txt");
        let wav = dir.join("meeting.wav");
        for path in [
            &state,
            &text,
            &wav,
            &bak_sibling_path(&state),
            &tmp_sibling_path(&text),
        ] {
            std::fs::write(path, b"fixture").unwrap();
        }

        delete_run_files(&state).unwrap();
        recover_orphan_bak_files_in_dir(&dir);
        delete_run_files(&state).unwrap();
        let remaining: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(remaining, [wav]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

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
            cpu_threads: 0,
            parakeet_tdt: Default::default(),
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
        let item = map_run_list_item(std::path::Path::new("C:\\runs\\state.json"), state);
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
