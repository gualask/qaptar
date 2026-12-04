use std::path::{Path, PathBuf};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::domain::{final_text_path, TranscriptionRunListItem};

use super::{bak_sibling_path, load_run_state, recover_orphan_bak_files_in_dir, tmp_sibling_path};

/// The newest runs whose checkpoint loads; unreadable ones are skipped.
pub(super) fn list_runs_in_dir(
    runs_dir: &std::path::Path,
    limit: u32,
) -> AppResult<Vec<TranscriptionRunListItem>> {
    if limit == 0 || !runs_dir.exists() {
        return Ok(Vec::new());
    }

    recover_orphan_bak_files_in_dir(runs_dir);
    let entries = read_run_state_entries_sorted(runs_dir)?;

    let mut out: Vec<TranscriptionRunListItem> = Vec::new();
    let want = limit as usize;

    for (path, _) in entries {
        if out.len() >= want {
            break;
        }

        if let Ok(state) = load_run_state(&path) {
            out.push(TranscriptionRunListItem::from_state(&path, state));
        }
    }
    Ok(out)
}

pub(super) fn clean_old_runs_in_dir(runs_dir: &std::path::Path, keep: u32) -> AppResult<u32> {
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
    let final_txt = final_text_path(run_state_path);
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

pub(super) fn archive_run_files(run_state_path: &Path) -> AppResult<PathBuf> {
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

pub(super) fn delete_run_files(run_state_path: &Path) -> AppResult<()> {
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
        assert!(list_runs_in_dir(&dir, 10).unwrap().is_empty());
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
}
