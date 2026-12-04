mod path;
mod runs;

use std::path::{Path, PathBuf};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::RunStorePort;
use crate::transcription::domain::{
    TranscriptionRunListItem, TranscriptionRunState, RUN_STATE_SCHEMA_VERSION,
};

use path::{compute_run_state_path, transcription_runs_dir};
use runs::{archive_run_files, clean_old_runs_in_dir, delete_run_files, list_runs_in_dir};

/// Checkpoints as JSON files in the profile's runs folder, written atomically
/// with a `.bak` for recovery.
pub struct FsRunStore {
    config_dir: Option<PathBuf>,
}

impl FsRunStore {
    /// Without a profile folder every run operation fails.
    pub fn new(config_dir: Option<PathBuf>) -> Self {
        Self { config_dir }
    }

    fn config_dir(&self) -> AppResult<&Path> {
        self.config_dir
            .as_deref()
            .ok_or_else(|| AppError::NotFound {
                what: "profile folder".into(),
            })
    }

    fn runs_dir(&self) -> AppResult<PathBuf> {
        self.config_dir().map(transcription_runs_dir)
    }
}

impl RunStorePort for FsRunStore {
    fn run_state_path(&self, wav_path: &Path) -> AppResult<PathBuf> {
        compute_run_state_path(self.config_dir()?, wav_path)
    }

    fn prepare_runs_dir(&self) -> AppResult<PathBuf> {
        let dir = self.runs_dir()?;
        std::fs::create_dir_all(&dir).map_err(|e| AppError::io_path("create runs dir", &dir, e))?;
        Ok(dir)
    }

    fn owns(&self, run_state_path: &Path) -> bool {
        self.runs_dir()
            .is_ok_and(|dir| run_state_path.parent() == Some(dir.as_path()))
            && run_state_path.extension().and_then(|e| e.to_str()) == Some("json")
    }

    fn exists(&self, run_state_path: &Path) -> bool {
        run_state_path.is_file()
    }

    fn load(&self, run_state_path: &Path) -> AppResult<TranscriptionRunState> {
        load_run_state(run_state_path)
    }

    fn save(&self, run_state_path: &Path, state: &TranscriptionRunState) -> AppResult<()> {
        save_run_state_atomic(run_state_path, state)
    }

    fn read_final_text(&self, final_txt_path: &Path) -> AppResult<Option<String>> {
        match std::fs::read_to_string(final_txt_path) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AppError::io_path("read final txt", final_txt_path, e)),
        }
    }

    fn write_final_text(&self, final_txt_path: &Path, text: &str) -> AppResult<()> {
        std::fs::create_dir_all(final_txt_path.parent().unwrap_or_else(|| Path::new(".")))
            .map_err(|e| AppError::io_path("create final dir", final_txt_path, e))?;
        write_atomic(
            final_txt_path,
            text.as_bytes(),
            "write final txt tmp",
            "rename final txt",
        )
    }

    fn list(&self, limit: u32) -> AppResult<Vec<TranscriptionRunListItem>> {
        list_runs_in_dir(&self.runs_dir()?, limit)
    }

    fn archive(&self, run_state_path: &Path) -> AppResult<PathBuf> {
        archive_run_files(run_state_path)
    }

    fn delete(&self, run_state_path: &Path) -> AppResult<()> {
        delete_run_files(run_state_path)
    }

    fn delete_all_but_newest(&self, keep: u32) -> AppResult<u32> {
        clean_old_runs_in_dir(&self.runs_dir()?, keep)
    }
}

fn load_run_state(path: &Path) -> AppResult<TranscriptionRunState> {
    if !path.exists() {
        try_recover_from_bak(path);
    }
    let s =
        std::fs::read_to_string(path).map_err(|e| AppError::io_path("read run state", path, e))?;
    let state: TranscriptionRunState = serde_json::from_str(&s)
        .map_err(|e| AppError::invalid_input(format!("invalid run state json: {e}")))?;
    if state.schema_version != RUN_STATE_SCHEMA_VERSION {
        return Err(AppError::invalid_input(format!(
            "unsupported run state schema version: {}",
            state.schema_version
        )));
    }
    Ok(state)
}

fn save_run_state_atomic(path: &Path, state: &TranscriptionRunState) -> AppResult<()> {
    let dir = path
        .parent()
        .ok_or_else(|| AppError::invalid_input("invalid run_state_path"))?;
    std::fs::create_dir_all(dir).map_err(|e| AppError::io_path("create run state dir", dir, e))?;

    let data = serde_json::to_vec_pretty(state)
        .map_err(|e| AppError::invalid_input(format!("serialize run state failed: {e}")))?;
    write_atomic(path, &data, "write run state tmp", "rename run state")
}

fn write_atomic(
    path: &Path,
    data: &[u8],
    write_tmp_op: &'static str,
    rename_op: &'static str,
) -> AppResult<()> {
    let tmp = tmp_sibling_path(path);
    let bak = bak_sibling_path(path);
    std::fs::write(&tmp, data).map_err(|e| AppError::io_path(write_tmp_op, &tmp, e))?;

    if path.exists() {
        let _ = std::fs::remove_file(&bak);
        let _ = std::fs::rename(path, &bak);
    }

    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::rename(&bak, path);
        return Err(AppError::io_path(rename_op, path, e));
    }
    let _ = std::fs::remove_file(&bak);
    Ok(())
}

/// If `path` is missing but its `.bak` sibling exists from an interrupted
/// `write_atomic`, restore it by renaming `.bak` back to `path`.
fn try_recover_from_bak(path: &Path) {
    let bak = bak_sibling_path(path);
    if bak.exists() && !path.exists() {
        let _ = std::fs::rename(&bak, path);
    }
}

/// Sweep a directory restoring orphan `*.json.bak` files left by interrupted
/// atomic writes (i.e. the `.json` sibling does not exist).
fn recover_orphan_bak_files_in_dir(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let bak_path = entry.path();
        let Some(name) = bak_path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(stripped) = name.strip_suffix(".bak") else {
            continue;
        };
        if !stripped.ends_with(".json") {
            continue;
        }
        let mut target = bak_path.clone();
        target.set_file_name(stripped);
        if !target.exists() {
            let _ = std::fs::rename(&bak_path, &target);
        }
    }
}

fn tmp_sibling_path(path: &Path) -> PathBuf {
    let mut tmp = path.to_path_buf();
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("state.json");
    tmp.set_file_name(format!("{name}.tmp"));
    tmp
}

fn bak_sibling_path(path: &Path) -> PathBuf {
    let mut bak = path.to_path_buf();
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("state.json");
    bak.set_file_name(format!("{name}.bak"));
    bak
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::domain::{
        new_run_state, ChunkStatus, ModelRef, TranscriptionOptions, TranscriptionRunChunking,
        TranscriptionRunWavRef,
    };

    fn base_options() -> TranscriptionOptions {
        TranscriptionOptions {
            model: ModelRef {
                repo_id: "istupakov/parakeet-tdt-0.6b-v3-onnx".to_string(),
                revision: Some("main".to_string()),
            },
            language: Some("it".to_string()),
            return_timestamps: false,
            max_new_tokens: 256,
            cpu_threads: 0,
            parakeet_tdt: Default::default(),
        }
    }

    #[test]
    fn save_and_load_run_state_roundtrip() {
        let dir = std::env::temp_dir().join("qaptar-run-state-tests");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("roundtrip.json");

        let wav = TranscriptionRunWavRef {
            path: "C:\\test.wav".to_string(),
            size_bytes: 123,
            modified_unix_ms: 456,
        };
        let chunking = TranscriptionRunChunking {
            sample_rate_hz: 16_000,
            chunk_len_s: 30.0,
            overlap_s: 3.0,
        };
        let state = new_run_state(wav, chunking, base_options(), vec![(0, 1600), (1000, 1600)]);

        save_run_state_atomic(&path, &state).unwrap();
        let loaded = load_run_state(&path).unwrap();

        assert_eq!(loaded.schema_version, state.schema_version);
        assert_eq!(loaded.wav.size_bytes, 123);
        assert_eq!(loaded.chunking.sample_rate_hz, 16_000);
        assert_eq!(loaded.chunks.len(), 2);
        assert_eq!(loaded.chunks[0].status, ChunkStatus::Pending);
        assert_eq!(
            loaded.base_options.model.repo_id,
            "istupakov/parakeet-tdt-0.6b-v3-onnx"
        );
        assert_eq!(loaded.chunks[0].options_used, loaded.base_options);
    }

    #[test]
    fn reads_a_checkpoint_written_before_the_module_split() {
        let dir = std::env::temp_dir().join(format!(
            "qaptar-run-fixture-{}-{}",
            std::process::id(),
            crate::shared::kernel::logging::now_ms()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("Riunione.hash.json");
        std::fs::write(&path, include_str!("fixtures/checkpoint_v1.json")).unwrap();

        let state = FsRunStore::new(None).load(&path).unwrap();

        assert_eq!(state.schema_version, RUN_STATE_SCHEMA_VERSION);
        assert_eq!(state.wav.path, "C:\\Registrazioni\\Riunione.wav");
        assert_eq!(state.wav.size_bytes, 1_920_044);
        assert_eq!(state.chunking.sample_rate_hz, 16_000);
        assert!(state.base_options.return_timestamps);
        assert_eq!(state.chunks.len(), 2);
        assert_eq!(state.chunks[0].status, ChunkStatus::Done);
        let result = state.chunks[0].result.as_ref().unwrap();
        assert_eq!(result.text, "Buongiorno a tutti.");
        assert_eq!(result.segments.as_ref().unwrap()[0].t1_s, 1.75);
        assert_eq!(state.chunks[1].status, ChunkStatus::Error);
        assert_eq!(state.chunks[1].error.as_deref(), Some("engine failed"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
