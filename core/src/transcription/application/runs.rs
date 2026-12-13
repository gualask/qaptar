use std::path::{Path, PathBuf};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::service::TranscriptionService;
use crate::transcription::application::types::FinalText;
use crate::transcription::domain::{
    KEEP_RECENT_RUNS, RUN_LIST_LIMIT, RunError, TranscriptionRunListItem, TranscriptionRunState,
    final_text_if_complete, final_text_path,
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

    /// The run's final transcript, once it is done. A file that is missing,
    /// deleted or never written, is written again from the checkpoint.
    pub fn final_text(&self, run_state_path: &Path) -> AppResult<Option<FinalText>> {
        let store = &self.ports().run_store;
        let file = final_text_path(run_state_path);
        if let Some(text) = store.read_final_text(&file)? {
            return Ok(Some(FinalText {
                text,
                not_rewritten: None,
            }));
        }
        let run = store.load(run_state_path)?;
        Ok(final_text_if_complete(&run).map(|text| FinalText {
            not_rewritten: store.write_final_text(&file, &text).err(),
            text,
        }))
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

    use crate::shared::audio::{AudioSpec, SampleFormat};
    use crate::shared::kernel::error::{AppError, AppResult};
    use crate::transcription::application::ports::{
        EngineTranscript, ModelFilesPort, ModelStorePort, ResolvedModel, RunStorePort,
        TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionPorts, WavFrames,
        WavSourcePort,
    };
    use crate::transcription::application::service::TranscriptionService;
    use crate::transcription::application::types::{
        OnTranscriptionEvent, StartOutcome, StartTranscriptionRequest, TranscriptionCallbacks,
        TranscriptionState,
    };
    use crate::transcription::domain::{
        CatalogFile, CatalogItem, ChunkStatus, HashedFile, ModelError, RunError, SpeakerTurn,
        Transcript, TranscriptionEvent, TranscriptionModel, TranscriptionOptions,
        TranscriptionRunListItem, TranscriptionRunState, TranscriptionRunWavRef, new_run_state,
    };

    /// An engine that loads any model and hears no speech.
    struct SilentEngine;

    impl TranscriptionEnginePort for SilentEngine {
        fn load(&self, _model: &ResolvedModel) -> AppResult<String> {
            Ok("CPU".into())
        }

        fn has_speech(&self, _model: &ResolvedModel, _audio: &[f32]) -> AppResult<bool> {
            Ok(false)
        }

        fn transcribe(&self, _req: TranscriptionEngineRequest<'_>) -> AppResult<EngineTranscript> {
            unreachable!("the engine hears no speech")
        }

        fn find_speakers(
            &self,
            _diarizer: &Path,
            _audio: &[f32],
            _should_cancel: &(dyn Fn() -> bool + Send + Sync),
        ) -> AppResult<Vec<SpeakerTurn>> {
            unreachable!("these tests never look for speakers")
        }
    }

    /// A store that holds every catalog file, or none and is offline.
    struct Store {
        has_model: bool,
    }

    impl ModelStorePort for Store {
        fn find(&self, _file: &CatalogFile) -> Option<PathBuf> {
            self.has_model.then(|| "store/model.gguf".into())
        }

        fn download(
            &self,
            _file: &CatalogFile,
            _on_bytes: &mut dyn FnMut(u64),
            should_cancel: &dyn Fn() -> bool,
        ) -> AppResult<PathBuf> {
            if should_cancel() {
                return Err(AppError::cancelled("download"));
            }
            Err(AppError::from_rule(ModelError::Download("offline".into())))
        }
    }

    struct NoFiles;

    impl ModelFilesPort for NoFiles {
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

    /// Every WAV is a second of silence, but `moved.wav` is gone and
    /// `broken.wav` cannot be read.
    struct Wavs;

    struct Silence {
        left: usize,
    }

    impl WavFrames for Silence {
        fn spec(&self) -> AudioSpec {
            AudioSpec {
                sample_rate_hz: 16_000,
                channels: 1,
                sample_format: SampleFormat::Float32,
            }
        }
        fn total_frames(&self) -> u64 {
            self.left as u64
        }
        fn read_next(&mut self, frames: usize) -> AppResult<Vec<f32>> {
            let read = frames.min(self.left);
            self.left -= read;
            Ok(vec![0.; read])
        }
    }

    impl WavSourcePort for Wavs {
        fn is_file(&self, path: &Path) -> bool {
            path != Path::new("moved.wav")
        }

        fn open_frames(&self, path: &Path) -> AppResult<Box<dyn WavFrames>> {
            if path == Path::new("broken.wav") {
                return Err(AppError::invalid_input("not a WAV"));
            }
            Ok(Box::new(Silence { left: 16_000 }))
        }

        fn fingerprint(&self, path: &Path) -> AppResult<TranscriptionRunWavRef> {
            Ok(TranscriptionRunWavRef {
                path: path.display().to_string(),
                size_bytes: 0,
                modified_unix_ms: 0,
            })
        }
    }

    /// What the `finished` run transcribed.
    const TEXT: &str = "Buongiorno a tutti.";

    /// What loading a checkpoint gives.
    type Checkpoint = fn() -> AppResult<TranscriptionRunState>;

    /// Runs in memory, each with its checkpoint.
    #[derive(Default)]
    struct MemoryRuns {
        checkpoints: Mutex<HashMap<PathBuf, Checkpoint>>,
        texts: Mutex<HashMap<PathBuf, String>>,
        /// No text can be written.
        full: bool,
        archived: Mutex<Vec<PathBuf>>,
        deleted: Mutex<Vec<PathBuf>>,
    }

    impl MemoryRuns {
        fn holding(run_state_path: &Path, checkpoint: Checkpoint) -> Arc<Self> {
            let runs = Self::default();
            runs.checkpoints
                .lock()
                .unwrap()
                .insert(run_state_path.to_path_buf(), checkpoint);
            Arc::new(runs)
        }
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
                Some(checkpoint) => checkpoint(),
                None => Err(AppError::io_path(
                    "read run state",
                    run_state_path,
                    std::io::ErrorKind::NotFound.into(),
                )),
            }
        }
        fn save(&self, run_state_path: &Path, _: &TranscriptionRunState) -> AppResult<()> {
            self.checkpoints
                .lock()
                .unwrap()
                .insert(run_state_path.to_path_buf(), finished);
            Ok(())
        }
        fn read_final_text(&self, final_txt_path: &Path) -> AppResult<Option<String>> {
            Ok(self.texts.lock().unwrap().get(final_txt_path).cloned())
        }
        fn write_final_text(&self, final_txt_path: &Path, text: &str) -> AppResult<()> {
            if self.full {
                return Err(AppError::io_path(
                    "write final txt",
                    final_txt_path,
                    std::io::ErrorKind::StorageFull.into(),
                ));
            }
            self.texts
                .lock()
                .unwrap()
                .insert(final_txt_path.to_path_buf(), text.to_string());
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
                engine: Arc::new(SilentEngine),
                model_store: Arc::new(Store { has_model }),
                model_files: Arc::new(NoFiles),
                wav_source: Arc::new(Wavs),
                run_store: Arc::clone(runs) as Arc<dyn RunStorePort>,
            },
            None,
        )
    }

    fn missing_model(error: &AppError) -> Option<TranscriptionModel> {
        match error.rule::<ModelError>()? {
            ModelError::Missing(CatalogItem::Model(model)) => Some(*model),
            ModelError::Missing(_) | ModelError::Download(_) => None,
        }
    }

    fn request(wav: &str) -> StartTranscriptionRequest {
        StartTranscriptionRequest {
            wav_path: PathBuf::from(wav),
            options: TranscriptionOptions::default(),
            allow_model_download: false,
            callbacks: TranscriptionCallbacks::default(),
        }
    }

    fn invalid_json() -> AppResult<TranscriptionRunState> {
        Err(AppError::from_rule(RunError::CheckpointInvalid(
            "expected value".into(),
        )))
    }

    fn unfinished() -> AppResult<TranscriptionRunState> {
        let wav = Wavs.fingerprint(Path::new("meeting.wav"))?;
        Ok(new_run_state(
            wav,
            16_000,
            TranscriptionOptions::default(),
            vec![(0, 16_000)],
        ))
    }

    fn finished() -> AppResult<TranscriptionRunState> {
        let mut run = unfinished()?;
        run.chunks[0].status = ChunkStatus::Done;
        run.chunks[0].result = Some(Transcript::from(TEXT.to_string()).into());
        Ok(run)
    }

    fn permission_denied() -> AppResult<TranscriptionRunState> {
        Err(AppError::io_path(
            "read run state",
            "runs/meeting.json",
            std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        ))
    }

    #[test]
    fn starting_a_wav_that_has_a_run_opens_that_run() {
        let run = PathBuf::from("runs/meeting.json");
        let runs = MemoryRuns::holding(&run, invalid_json);

        let outcome = service(&runs).start(request("meeting.wav")).unwrap();

        assert!(
            matches!(outcome, StartOutcome::Existing { run_state_path } if run_state_path == run)
        );
    }

    #[test]
    fn restart_refuses_the_checkpoint_of_another_wav() {
        let other = PathBuf::from("runs/other.json");
        let runs = MemoryRuns::holding(&other, invalid_json);

        let result = service(&runs).restart(&other, request("meeting.wav"));

        assert!(matches!(
            result.unwrap_err().rule::<RunError>(),
            Some(RunError::CheckpointOfAnotherWav)
        ));
        assert!(runs.archived.lock().unwrap().is_empty());
    }

    #[test]
    fn restart_keeps_a_checkpoint_it_cannot_recover() {
        let run = PathBuf::from("runs/meeting.json");
        let runs = MemoryRuns::holding(&run, permission_denied);

        let result = service(&runs).restart(&run, request("meeting.wav"));

        assert!(matches!(result, Err(AppError::IoPath { .. })));
        assert!(runs.archived.lock().unwrap().is_empty());
    }

    /// Transcribes the WAV again, allowed to download, and waits for the end.
    fn restart_to_its_end(
        service: &TranscriptionService,
        run: &Path,
        wav: &str,
        on_event: OnTranscriptionEvent,
    ) -> TranscriptionState {
        let (ended_tx, ended_rx) = std::sync::mpsc::channel();
        let ended_tx = Mutex::new(ended_tx);
        let request = StartTranscriptionRequest {
            allow_model_download: true,
            callbacks: TranscriptionCallbacks {
                on_event: Some(on_event),
                on_finished: Some(Arc::new(move |state, _| {
                    ended_tx.lock().unwrap().send(state).unwrap();
                })),
                ..Default::default()
            },
            ..request(wav)
        };
        service.restart(run, request).unwrap();
        ended_rx.recv().unwrap()
    }

    #[test]
    fn restart_puts_the_new_run_in_place_of_a_finished_or_broken_one() {
        for checkpoint in [finished, invalid_json] {
            let run = PathBuf::from("runs/meeting.json");
            let runs = MemoryRuns::holding(&run, checkpoint);
            let archive = Arc::new(Mutex::new(None));
            let reported = Arc::clone(&archive);

            let end = restart_to_its_end(
                &service(&runs),
                &run,
                "meeting.wav",
                Arc::new(move |event| {
                    if let TranscriptionEvent::OldRunArchived { dir } = event {
                        *reported.lock().unwrap() = Some(dir);
                    }
                }),
            );

            assert!(matches!(end, TranscriptionState::Completed { .. }));
            assert_eq!(*runs.archived.lock().unwrap(), vec![run.clone()]);
            assert_eq!(
                archive.lock().unwrap().as_deref(),
                Some(Path::new("runs/recovery/1"))
            );
            assert!(runs.exists(&run));
        }
    }

    #[test]
    fn a_restart_that_fails_before_transcribing_keeps_the_run() {
        for (wav, has_model) in [("meeting.wav", false), ("broken.wav", true)] {
            let run = Path::new("runs").join(Path::new(wav).with_extension("json"));
            let runs = MemoryRuns::holding(&run, finished);
            let service = service_with(&runs, has_model);

            let end = restart_to_its_end(&service, &run, wav, Arc::new(|_| {}));

            assert!(matches!(end, TranscriptionState::Error { .. }), "{wav}");
            assert!(runs.archived.lock().unwrap().is_empty(), "{wav}");
        }
    }

    #[test]
    fn a_restart_stopped_during_the_download_keeps_the_run() {
        let run = PathBuf::from("runs/meeting.json");
        let runs = MemoryRuns::holding(&run, finished);
        let service = Arc::new(service_with(&runs, false));
        let stopping = Arc::clone(&service);

        let end = restart_to_its_end(
            &service,
            &run,
            "meeting.wav",
            Arc::new(move |event| {
                if matches!(event, TranscriptionEvent::ResolvingModel) {
                    stopping.cancel().unwrap();
                }
            }),
        );

        assert!(matches!(end, TranscriptionState::Cancelled { .. }));
        assert!(runs.archived.lock().unwrap().is_empty());
    }

    #[test]
    fn restart_keeps_the_run_of_a_wav_that_is_gone() {
        let run = PathBuf::from("runs/moved.json");
        let runs = MemoryRuns::holding(&run, finished);
        let service = service(&runs);

        let error = service.restart(&run, request("moved.wav")).unwrap_err();

        assert!(matches!(
            error.rule::<RunError>(),
            Some(RunError::WavMissing(_))
        ));
        assert!(runs.archived.lock().unwrap().is_empty());
        assert!(!service.is_busy());
    }

    #[test]
    fn without_the_model_nothing_starts_until_the_download_is_allowed() {
        let runs = Arc::new(MemoryRuns::default());
        let service = service_with(&runs, false);

        let refused = service.start(request("meeting.wav")).unwrap_err();

        assert_eq!(missing_model(&refused), Some(TranscriptionModel::Cohere));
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
    fn restart_without_the_model_keeps_the_run() {
        let run = PathBuf::from("runs/meeting.json");
        let runs = MemoryRuns::holding(&run, finished);

        let result = service_with(&runs, false).restart(&run, request("meeting.wav"));

        assert!(missing_model(&result.unwrap_err()).is_some());
        assert!(runs.archived.lock().unwrap().is_empty());
    }

    #[test]
    fn a_finished_run_without_its_text_file_gets_it_back() {
        let run = PathBuf::from("runs/meeting.json");
        let runs = MemoryRuns::holding(&run, finished);

        let found = service(&runs).final_text(&run).unwrap().unwrap();

        assert_eq!(found.text, TEXT);
        assert!(found.not_rewritten.is_none());
        let texts = runs.texts.lock().unwrap();
        assert_eq!(texts[Path::new("runs/meeting.final.txt")], TEXT);
    }

    #[test]
    fn a_text_that_cannot_be_written_again_is_still_given() {
        let run = PathBuf::from("runs/meeting.json");
        let runs = Arc::new(MemoryRuns {
            full: true,
            ..Default::default()
        });
        runs.save(&run, &finished().unwrap()).unwrap();

        let found = service(&runs).final_text(&run).unwrap().unwrap();

        assert_eq!(found.text, TEXT);
        assert!(matches!(found.not_rewritten, Some(AppError::IoPath { .. })));
    }

    #[test]
    fn a_text_file_changed_by_hand_is_left_as_it_is() {
        let run = PathBuf::from("runs/meeting.json");
        let runs = MemoryRuns::holding(&run, finished);
        let file = Path::new("runs/meeting.final.txt");
        runs.write_final_text(file, "Corretto a mano.").unwrap();

        let found = service(&runs).final_text(&run).unwrap().unwrap();

        assert_eq!(found.text, "Corretto a mano.");
        assert_eq!(runs.texts.lock().unwrap()[file], "Corretto a mano.");
    }

    #[test]
    fn an_unfinished_run_has_no_final_text() {
        let run = PathBuf::from("runs/meeting.json");
        let runs = MemoryRuns::holding(&run, unfinished);

        assert!(service(&runs).final_text(&run).unwrap().is_none());
        assert!(runs.texts.lock().unwrap().is_empty());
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
