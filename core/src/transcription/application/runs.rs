use std::path::{Path, PathBuf};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::service::TranscriptionService;
use crate::transcription::domain::{
    KEEP_RECENT_RUNS, RUN_LIST_LIMIT, RunError, TranscriptionRunListItem, TranscriptionRunState,
    final_text_path,
};

/// The runs kept in the profile: listing, reading, deleting, cleaning.
impl TranscriptionService {
    pub fn list_runs(&self) -> AppResult<Vec<TranscriptionRunListItem>> {
        self.ports().run_store.list(RUN_LIST_LIMIT)
    }

    /// The WAV's run, when it has one.
    pub fn run_for_wav(&self, wav_path: &Path) -> AppResult<Option<PathBuf>> {
        let run_state_path = self.ports().run_store.run_state_path(wav_path)?;
        Ok(self
            .ports()
            .run_store
            .exists(&run_state_path)
            .then_some(run_state_path))
    }

    pub fn run_exists(&self, run_state_path: &Path) -> bool {
        self.ports().run_store.exists(run_state_path)
    }

    pub fn load_run(&self, run_state_path: &Path) -> AppResult<TranscriptionRunState> {
        self.ports().run_store.load(run_state_path)
    }

    /// The run's final transcript, once it has been written.
    pub fn final_text(&self, run_state_path: &Path) -> AppResult<Option<String>> {
        self.ports()
            .run_store
            .read_final_text(&final_text_path(run_state_path))
    }

    /// The folder holding the runs, created if missing.
    pub fn prepare_runs_dir(&self) -> AppResult<PathBuf> {
        self.ports().run_store.prepare_runs_dir()
    }

    /// Deletes a run of this profile, never a file outside its runs folder.
    pub fn delete_run(&self, run_state_path: &Path) -> AppResult<()> {
        self.ensure_no_job()?;
        if !self.ports().run_store.owns(run_state_path) {
            return Err(AppError::from_rule(RunError::RunNotInProfile));
        }
        self.ports().run_store.delete(run_state_path)
    }

    /// Deletes all but the newest `KEEP_RECENT_RUNS` runs, returning how many went.
    pub fn clean_runs(&self) -> AppResult<u32> {
        self.ensure_no_job()?;
        self.ports()
            .run_store
            .delete_all_but_newest(KEEP_RECENT_RUNS)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use crate::shared::kernel::error::{AppError, AppResult};
    use crate::transcription::application::ports::{
        DecodedWav, HardwareProbePort, ModelFilesPort, ModelStorePort, RunStorePort,
        TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionEngineResponse,
        TranscriptionPorts, WavSourcePort,
    };
    use crate::transcription::application::preferences::TranscriptionDefaults;
    use crate::transcription::application::service::TranscriptionService;
    use crate::transcription::application::types::{
        RestartOutcome, StartOutcome, StartTranscriptionRequest,
    };
    use crate::transcription::domain::{
        ArchKind, HardwareCapabilities, HashedFile, ModelError, ModelVariant, OsKind,
        ParakeetModelFiles, ParakeetResolvedPrecision, RunError, TranscriptionRunListItem,
        TranscriptionRunState, TranscriptionRunWavRef,
    };

    struct NoEngine;

    impl TranscriptionEnginePort for NoEngine {
        fn transcribe(
            &self,
            _req: TranscriptionEngineRequest<'_>,
        ) -> AppResult<TranscriptionEngineResponse> {
            unreachable!("these tests never transcribe")
        }
    }

    /// A store that holds the model, or not.
    struct Store {
        has_model: bool,
    }

    impl ModelStorePort for Store {
        fn find(&self, _variant: &ModelVariant) -> Option<ParakeetModelFiles> {
            self.has_model.then(|| ParakeetModelFiles {
                encoder: "store/encoder".into(),
                decoder: "store/decoder".into(),
                vocab: "store/vocab".into(),
            })
        }

        fn download(
            &self,
            _variant: &ModelVariant,
            _on_bytes: &mut dyn FnMut(u64),
            _should_cancel: &dyn Fn() -> bool,
        ) -> AppResult<ParakeetModelFiles> {
            unreachable!("these tests never download")
        }
    }

    impl ModelFilesPort for NoEngine {
        fn has_file(&self, _path: &Path, _size: u64) -> bool {
            false
        }

        fn hash_files(
            &self,
            _dir: &Path,
            _sizes: &[u64],
            _on_bytes: &mut dyn FnMut(u64, u64),
            _should_cancel: &dyn Fn() -> bool,
        ) -> AppResult<Vec<HashedFile>> {
            unreachable!("these tests never search")
        }
    }

    impl HardwareProbePort for NoEngine {
        fn capabilities(&self) -> HardwareCapabilities {
            HardwareCapabilities {
                os: OsKind::Windows,
                arch: ArchKind::X86_64,
                has_avx2: false,
                has_avx_vnni: false,
                has_avx512_vnni: false,
                apple_silicon: false,
            }
        }
    }

    impl WavSourcePort for NoEngine {
        fn is_file(&self, _path: &Path) -> bool {
            true
        }

        fn read_f32_interleaved(&self, _path: &Path) -> AppResult<DecodedWav> {
            // A started job ends here, before reaching the engine.
            Err(AppError::invalid_input("no audio in these tests"))
        }

        fn fingerprint(&self, path: &Path) -> AppResult<TranscriptionRunWavRef> {
            Ok(TranscriptionRunWavRef {
                path: path.display().to_string(),
                size_bytes: 0,
                modified_unix_ms: 0,
            })
        }
    }

    /// Runs in memory: each checkpoint loads, or fails with the error given.
    #[derive(Default)]
    struct MemoryRuns {
        checkpoints: Mutex<HashMap<PathBuf, fn() -> AppError>>,
        archived: Mutex<Vec<PathBuf>>,
        deleted: Mutex<Vec<PathBuf>>,
    }

    impl RunStorePort for MemoryRuns {
        fn run_state_path(&self, wav_path: &Path) -> AppResult<PathBuf> {
            Ok(Path::new("runs").join(wav_path.with_extension("json").file_name().unwrap()))
        }
        fn prepare_runs_dir(&self) -> AppResult<PathBuf> {
            Ok(PathBuf::from("runs"))
        }
        fn owns(&self, run_state_path: &Path) -> bool {
            run_state_path.parent() == Some(Path::new("runs"))
        }
        fn exists(&self, run_state_path: &Path) -> bool {
            self.checkpoints
                .lock()
                .unwrap()
                .contains_key(run_state_path)
        }
        fn load(&self, run_state_path: &Path) -> AppResult<TranscriptionRunState> {
            match self.checkpoints.lock().unwrap().get(run_state_path) {
                Some(error) => Err(error()),
                None => Err(AppError::NotFound { what: "run".into() }),
            }
        }
        fn save(&self, _: &Path, _: &TranscriptionRunState) -> AppResult<()> {
            Ok(())
        }
        fn read_final_text(&self, _: &Path) -> AppResult<Option<String>> {
            Ok(None)
        }
        fn write_final_text(&self, _: &Path, _: &str) -> AppResult<()> {
            Ok(())
        }
        fn list(&self, _limit: u32) -> AppResult<Vec<TranscriptionRunListItem>> {
            Ok(Vec::new())
        }
        fn archive(&self, run_state_path: &Path) -> AppResult<PathBuf> {
            self.checkpoints.lock().unwrap().remove(run_state_path);
            self.archived
                .lock()
                .unwrap()
                .push(run_state_path.to_path_buf());
            Ok(PathBuf::from("runs/recovery/1"))
        }
        fn delete(&self, run_state_path: &Path) -> AppResult<()> {
            self.deleted
                .lock()
                .unwrap()
                .push(run_state_path.to_path_buf());
            Ok(())
        }
        fn delete_all_but_newest(&self, _keep: u32) -> AppResult<u32> {
            Ok(0)
        }
    }

    fn service(runs: &Arc<MemoryRuns>) -> TranscriptionService {
        service_with(runs, true)
    }

    fn service_with(runs: &Arc<MemoryRuns>, has_model: bool) -> TranscriptionService {
        TranscriptionService::new(
            TranscriptionPorts {
                engine: Arc::new(NoEngine),
                model_store: Arc::new(Store { has_model }),
                model_files: Arc::new(NoEngine),
                hardware: Arc::new(NoEngine),
                wav_source: Arc::new(NoEngine),
                run_store: Arc::clone(runs) as Arc<dyn RunStorePort>,
            },
            None,
        )
    }

    fn missing_model(error: &AppError) -> Option<ParakeetResolvedPrecision> {
        match error.rule::<ModelError>()? {
            ModelError::Missing(precision) => Some(*precision),
            ModelError::Download(_) => None,
        }
    }

    fn request(wav: &str) -> StartTranscriptionRequest {
        StartTranscriptionRequest {
            wav_path: PathBuf::from(wav),
            defaults: TranscriptionDefaults::default(),
            allow_model_download: false,
            on_started: None,
            on_progress: None,
            on_model_download: None,
            on_event: None,
            on_chunk: None,
            on_finished: None,
        }
    }

    fn invalid_json() -> AppError {
        AppError::from_rule(RunError::CheckpointInvalid("expected value".into()))
    }

    fn permission_denied() -> AppError {
        AppError::io_path(
            "read run state",
            "runs/meeting.json",
            std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        )
    }

    #[test]
    fn starting_a_wav_that_has_a_run_opens_that_run() {
        let runs = Arc::new(MemoryRuns::default());
        let run = PathBuf::from("runs/meeting.json");
        runs.checkpoints
            .lock()
            .unwrap()
            .insert(run.clone(), invalid_json);

        let outcome = service(&runs).start(request("meeting.wav")).unwrap();

        assert!(
            matches!(outcome, StartOutcome::Existing { run_state_path } if run_state_path == run)
        );
    }

    #[test]
    fn restart_refuses_the_checkpoint_of_another_wav() {
        let runs = Arc::new(MemoryRuns::default());
        let other = PathBuf::from("runs/other.json");
        runs.checkpoints
            .lock()
            .unwrap()
            .insert(other.clone(), invalid_json);

        let result = service(&runs).restart(&other, request("meeting.wav"));

        assert!(matches!(
            result.unwrap_err().rule::<RunError>(),
            Some(RunError::CheckpointOfAnotherWav)
        ));
        assert!(runs.archived.lock().unwrap().is_empty());
    }

    #[test]
    fn restart_keeps_a_checkpoint_it_cannot_recover() {
        let runs = Arc::new(MemoryRuns::default());
        let run = PathBuf::from("runs/meeting.json");
        runs.checkpoints
            .lock()
            .unwrap()
            .insert(run.clone(), permission_denied);

        let result = service(&runs).restart(&run, request("meeting.wav"));

        assert!(matches!(result, Err(AppError::IoPath { .. })));
        assert!(runs.archived.lock().unwrap().is_empty());
    }

    #[test]
    fn restart_archives_a_broken_checkpoint_before_starting_again() {
        let runs = Arc::new(MemoryRuns::default());
        let run = PathBuf::from("runs/meeting.json");
        runs.checkpoints
            .lock()
            .unwrap()
            .insert(run.clone(), invalid_json);
        let service = service(&runs);

        let outcome = service.restart(&run, request("meeting.wav")).unwrap();

        assert!(matches!(outcome, RestartOutcome::Restarted { .. }));
        assert_eq!(*runs.archived.lock().unwrap(), vec![run]);
        assert!(service.is_busy());
    }

    #[test]
    fn without_the_model_nothing_starts_until_the_download_is_allowed() {
        let runs = Arc::new(MemoryRuns::default());
        let service = service_with(&runs, false);

        let refused = service.start(request("meeting.wav")).unwrap_err();

        assert_eq!(
            missing_model(&refused),
            Some(ParakeetResolvedPrecision::Balanced)
        );
        assert!(!service.is_busy());

        let allowed = StartTranscriptionRequest {
            allow_model_download: true,
            ..request("meeting.wav")
        };
        assert!(matches!(
            service.start(allowed),
            Ok(StartOutcome::Started { .. })
        ));
    }

    #[test]
    fn restart_without_the_model_keeps_the_checkpoint() {
        let runs = Arc::new(MemoryRuns::default());
        let run = PathBuf::from("runs/meeting.json");
        runs.checkpoints
            .lock()
            .unwrap()
            .insert(run.clone(), invalid_json);

        let result = service_with(&runs, false).restart(&run, request("meeting.wav"));

        assert!(missing_model(&result.unwrap_err()).is_some());
        assert!(runs.archived.lock().unwrap().is_empty());
    }

    #[test]
    fn delete_refuses_files_outside_the_runs_folder() {
        let runs = Arc::new(MemoryRuns::default());
        let service = service(&runs);

        assert!(matches!(
            service
                .delete_run(Path::new("elsewhere/meeting.json"))
                .unwrap_err()
                .rule::<RunError>(),
            Some(RunError::RunNotInProfile)
        ));
        service.delete_run(Path::new("runs/meeting.json")).unwrap();

        assert_eq!(
            *runs.deleted.lock().unwrap(),
            vec![PathBuf::from("runs/meeting.json")]
        );
    }
}
