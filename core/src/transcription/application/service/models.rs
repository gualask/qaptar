//! The models: where their files are, and the jobs that download them or
//! find them in a folder. One job at a time, transcription included.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    ModelFilesPort, ModelLocations, ModelLocationsPort, ModelStorePort, ResolvedModel,
};
use crate::transcription::application::service::state::{Inner, TranscriptionJob};
use crate::transcription::application::types::{
    ModelJob, ModelJobOutcome, ModelJobRequest, ModelProgress, ModelStatus, OnModelProgress,
    TranscriptionState,
};
use crate::transcription::domain::{
    CATALOG, CatalogFile, CatalogItem, ModelError, TranscriptionModel, TranscriptionOptions,
    catalog_file, catalog_sizes, match_files, run_files,
};

use super::TranscriptionService;

pub(super) struct ModelLibrary {
    store: Arc<dyn ModelStorePort>,
    files: Arc<dyn ModelFilesPort>,
    /// Missing without a profile folder: the locations then last until the
    /// app closes.
    saved: Option<Arc<dyn ModelLocationsPort>>,
    locations: Mutex<ModelLocations>,
}

/// The model a transcription job uses, and whether it may download it.
pub(super) struct JobModel {
    pub library: Arc<ModelLibrary>,
    pub allow_download: bool,
}

impl ModelLibrary {
    pub(super) fn new(
        store: Arc<dyn ModelStorePort>,
        files: Arc<dyn ModelFilesPort>,
        saved: Option<Arc<dyn ModelLocationsPort>>,
    ) -> Self {
        let locations = saved.as_ref().map(|saved| saved.load()).unwrap_or_default();
        Self {
            store,
            files,
            saved,
            locations: Mutex::new(locations),
        }
    }

    /// Fails with `ModelError::Missing` when a file a run with `options`
    /// needs is not on the computer and the user has not agreed to
    /// download it.
    pub(super) fn ensure_available(
        &self,
        options: &TranscriptionOptions,
        allow_download: bool,
    ) -> AppResult<()> {
        if allow_download {
            return Ok(());
        }
        match self.missing(options.model, options.speaker_lines).first() {
            None => Ok(()),
            Some(file) => Err(AppError::from_rule(ModelError::Missing(file.item))),
        }
    }

    /// Where the file is: where it was found, else the store. Neither
    /// hashes nor uses the network.
    fn locate(&self, file: &CatalogFile) -> Option<PathBuf> {
        let found = self.locations.lock().unwrap().get(file.item).cloned();
        found
            .filter(|path| self.files.has_file(path, file.size))
            .or_else(|| self.store.find(file))
    }

    /// The files a run with `model` needs that are not on the computer,
    /// the model's first.
    fn missing(&self, model: TranscriptionModel, speaker_lines: bool) -> Vec<&'static CatalogFile> {
        run_files(model, speaker_lines)
            .iter()
            .copied()
            .filter(|file| self.locate(file).is_none())
            .collect()
    }

    pub(super) fn status(&self) -> Vec<ModelStatus> {
        CATALOG
            .iter()
            .filter_map(|file| match file.item {
                CatalogItem::Model(model) => Some(ModelStatus {
                    model,
                    total_bytes: file.size,
                    present: self.locate(file).is_some(),
                }),
                CatalogItem::SpeechDetector | CatalogItem::Diarizer => None,
            })
            .collect()
    }

    /// The size of the item's file when it is not on the computer: what
    /// downloading it would take.
    pub(super) fn missing_bytes(&self, item: CatalogItem) -> Option<u64> {
        let file = catalog_file(item);
        self.locate(file).is_none().then_some(file.size)
    }

    /// The files of a run with `options`, where they are, or downloaded
    /// when the user agreed to.
    pub(super) fn resolve(
        &self,
        options: &TranscriptionOptions,
        allow_download: bool,
        on_progress: Option<&OnModelProgress>,
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<ResolvedModel> {
        self.ensure_available(options, allow_download)?;
        self.fetch(
            options.model,
            options.speaker_lines,
            on_progress,
            should_cancel,
        )
    }

    /// The files a run with `model` needs, downloading the ones that are
    /// not on the computer; the progress counts only what is downloaded.
    fn fetch(
        &self,
        model: TranscriptionModel,
        speaker_lines: bool,
        on_progress: Option<&OnModelProgress>,
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<ResolvedModel> {
        let to_download: u64 = self
            .missing(model, speaker_lines)
            .iter()
            .map(|file| file.size)
            .sum();
        let mut progress = Progress::new(on_progress);
        let mut downloaded = 0;
        let download_if_missing = |file: &CatalogFile| -> AppResult<PathBuf> {
            if let Some(path) = self.locate(file) {
                return Ok(path);
            }
            let before = downloaded;
            let path = self.store.download(
                file,
                &mut |bytes| progress.report(before + bytes, to_download),
                should_cancel,
            )?;
            downloaded += file.size;
            Ok(path)
        };
        let files = run_files(model, speaker_lines).try_map(download_if_missing)?;
        Ok(ResolvedModel { model, files })
    }

    /// Looks for the catalog files under `dir`, and remembers the ones
    /// found.
    fn scan(
        &self,
        dir: &Path,
        on_progress: Option<&OnModelProgress>,
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<Vec<CatalogItem>> {
        let mut progress = Progress::new(on_progress);
        let hashed = self.files.hash_files(
            dir,
            &catalog_sizes(),
            &mut |done, total| progress.report(done, total),
            should_cancel,
        )?;
        let found = match_files(&hashed);
        if !found.is_empty() {
            let mut locations = self.locations.lock().unwrap();
            for (item, path) in &found {
                locations.set(*item, path.clone());
            }
            if let Some(saved) = &self.saved {
                saved.save(&locations)?;
            }
        }
        Ok(found.into_iter().map(|(item, _)| item).collect())
    }

    /// Runs a model job to its outcome.
    fn run(
        &self,
        job: &ModelJob,
        on_progress: Option<&OnModelProgress>,
        should_cancel: &dyn Fn() -> bool,
    ) -> ModelJobOutcome {
        let result = match job {
            ModelJob::Download(model) => self
                .fetch(*model, false, on_progress, should_cancel)
                .map(|_| ModelJobOutcome::Downloaded(*model)),
            ModelJob::Scan(dir) => self
                .scan(dir, on_progress, should_cancel)
                .map(ModelJobOutcome::Found),
        };
        match result {
            Ok(outcome) => outcome,
            Err(AppError::Cancelled { .. }) => ModelJobOutcome::Cancelled,
            Err(error) => ModelJobOutcome::Failed(Arc::new(error)),
        }
    }
}

/// Reports progress once per percent: each report redraws the app.
struct Progress<'a> {
    on_progress: Option<&'a OnModelProgress>,
    percent: Option<u8>,
}

impl<'a> Progress<'a> {
    fn new(on_progress: Option<&'a OnModelProgress>) -> Self {
        Self {
            on_progress,
            percent: None,
        }
    }

    fn report(&mut self, done_bytes: u64, total_bytes: u64) {
        let percent = (done_bytes.saturating_mul(100) / total_bytes.max(1)).min(100) as u8;
        if self.percent == Some(percent) {
            return;
        }
        self.percent = Some(percent);
        if let Some(on_progress) = self.on_progress {
            on_progress(ModelProgress {
                done_bytes,
                total_bytes,
                percent,
            });
        }
    }
}

impl TranscriptionService {
    /// Each model and whether it is on the computer.
    pub fn model_status(&self) -> Vec<ModelStatus> {
        self.models.status()
    }

    /// The size of the speech detector's or the diarizer's file when it is
    /// not on the computer.
    pub fn missing_bytes(&self, item: CatalogItem) -> Option<u64> {
        self.models.missing_bytes(item)
    }

    /// Downloads a model's files, or looks for the catalog files in a
    /// folder, in the background; `cancel` stops it.
    pub fn start_model_job(&self, req: ModelJobRequest) -> AppResult<()> {
        let ModelJobRequest {
            job,
            on_progress,
            on_finished,
        } = req;
        let job_id = self.ensure_idle()?;
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut inner = self.inner.lock().unwrap();
            inner.state = match &job {
                ModelJob::Download(model) => TranscriptionState::Downloading { model: *model },
                ModelJob::Scan(dir) => TranscriptionState::Scanning { dir: dir.clone() },
            };
            inner.job = Some(TranscriptionJob {
                id: job_id,
                stop: Arc::clone(&stop),
                stop_requested_by_user: Arc::new(AtomicBool::new(false)),
            });
        }
        let library = Arc::clone(&self.models);
        let inner = Arc::clone(&self.inner);
        thread::spawn(move || {
            let should_cancel = || stop.load(Ordering::Relaxed);
            let outcome = library.run(&job, on_progress.as_ref(), &should_cancel);
            finish_model_job(&inner, job_id);
            if let Some(on_finished) = on_finished {
                on_finished(outcome);
            }
        });
        Ok(())
    }
}

fn finish_model_job(inner: &Mutex<Inner>, job_id: u64) {
    let mut inner = inner.lock().unwrap();
    if inner.job.as_ref().is_some_and(|job| job.id == job_id) {
        inner.job = None;
        inner.state = TranscriptionState::Idle;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::transcription::domain::HashedFile;

    const COHERE: TranscriptionModel = TranscriptionModel::Cohere;
    const NANO: TranscriptionModel = TranscriptionModel::CohereNano;
    const EVERY_FILE: [CatalogItem; 4] = [
        CatalogItem::Model(COHERE),
        CatalogItem::Model(NANO),
        CatalogItem::SpeechDetector,
        CatalogItem::Diarizer,
    ];

    fn options(model: TranscriptionModel) -> TranscriptionOptions {
        TranscriptionOptions {
            model,
            ..TranscriptionOptions::default()
        }
    }

    fn with_speaker_lines(model: TranscriptionModel) -> TranscriptionOptions {
        TranscriptionOptions {
            speaker_lines: true,
            ..options(model)
        }
    }

    /// A store that holds some files and records the ones it downloads.
    struct Store {
        held: Vec<CatalogItem>,
        downloaded: Mutex<Vec<CatalogItem>>,
    }

    impl ModelStorePort for Store {
        fn find(&self, file: &CatalogFile) -> Option<PathBuf> {
            self.held
                .contains(&file.item)
                .then(|| PathBuf::from("store").join(file.file_name))
        }

        fn download(
            &self,
            file: &CatalogFile,
            on_bytes: &mut dyn FnMut(u64),
            _should_cancel: &dyn Fn() -> bool,
        ) -> AppResult<PathBuf> {
            self.downloaded.lock().unwrap().push(file.item);
            on_bytes(file.size);
            Ok(PathBuf::from("downloaded").join(file.file_name))
        }
    }

    /// Files that exist, and what a folder search finds.
    #[derive(Default)]
    struct Disk {
        existing: Mutex<HashSet<PathBuf>>,
        found: Vec<HashedFile>,
    }

    impl ModelFilesPort for Disk {
        fn has_file(&self, path: &Path, _size: u64) -> bool {
            self.existing.lock().unwrap().contains(path)
        }

        fn hash_files(
            &self,
            _dir: &Path,
            _sizes: &[u64],
            _on_bytes: &mut dyn FnMut(u64, u64),
            _should_cancel: &dyn Fn() -> bool,
        ) -> AppResult<Vec<HashedFile>> {
            Ok(self.found.clone())
        }
    }

    #[derive(Default)]
    struct Saved {
        locations: Mutex<ModelLocations>,
    }

    impl ModelLocationsPort for Saved {
        fn load(&self) -> ModelLocations {
            self.locations.lock().unwrap().clone()
        }

        fn save(&self, locations: &ModelLocations) -> AppResult<()> {
            *self.locations.lock().unwrap() = locations.clone();
            Ok(())
        }
    }

    fn store(held: &[CatalogItem]) -> Arc<Store> {
        Arc::new(Store {
            held: held.to_vec(),
            downloaded: Mutex::new(Vec::new()),
        })
    }

    fn library(store: Arc<Store>, disk: Arc<Disk>, saved: Arc<Saved>) -> ModelLibrary {
        ModelLibrary::new(store, disk, Some(saved))
    }

    fn in_store(item: CatalogItem) -> PathBuf {
        PathBuf::from("store").join(catalog_file(item).file_name)
    }

    #[test]
    fn a_found_file_comes_before_the_store_and_a_gone_one_falls_back_to_it() {
        let found = PathBuf::from("found/cohere.gguf");
        let disk = Arc::new(Disk::default());
        disk.existing.lock().unwrap().insert(found.clone());
        let saved = Arc::new(Saved::default());
        saved.locations.lock().unwrap().cohere = Some(found.clone());
        let library = library(store(&EVERY_FILE), Arc::clone(&disk), saved);
        let resolve = || {
            library
                .resolve(&options(COHERE), false, None, &|| false)
                .unwrap()
        };

        assert_eq!(resolve().files.model, found);
        assert_eq!(
            resolve().files.speech_detector,
            in_store(CatalogItem::SpeechDetector)
        );

        disk.existing.lock().unwrap().clear();
        assert_eq!(resolve().files.model, in_store(CatalogItem::Model(COHERE)));
    }

    #[test]
    fn without_the_model_the_job_asks_before_downloading() {
        let store = store(&[]);
        let library = library(
            Arc::clone(&store),
            Arc::new(Disk::default()),
            Arc::new(Saved::default()),
        );

        let error = library
            .resolve(&options(COHERE), false, None, &|| false)
            .unwrap_err();

        assert!(matches!(
            error.rule::<ModelError>(),
            Some(ModelError::Missing(CatalogItem::Model(
                TranscriptionModel::Cohere
            )))
        ));
        assert!(library.ensure_available(&options(COHERE), true).is_ok());
        assert!(library.status().iter().all(|status| !status.present));
        assert!(store.downloaded.lock().unwrap().is_empty());
    }

    #[test]
    fn with_the_model_alone_the_job_asks_for_the_speech_detector() {
        let library = library(
            store(&[CatalogItem::Model(COHERE)]),
            Arc::new(Disk::default()),
            Arc::new(Saved::default()),
        );

        let error = library
            .resolve(&options(COHERE), false, None, &|| false)
            .unwrap_err();

        assert!(matches!(
            error.rule::<ModelError>(),
            Some(ModelError::Missing(CatalogItem::SpeechDetector))
        ));
        assert!(library.status()[0].present, "the model itself is there");
        assert_eq!(
            library.missing_bytes(CatalogItem::SpeechDetector),
            Some(catalog_file(CatalogItem::SpeechDetector).size)
        );
    }

    #[test]
    fn a_download_fetches_the_missing_files_and_counts_only_their_bytes() {
        let progress = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&progress);
        let on_progress: OnModelProgress = Arc::new(move |p: ModelProgress| {
            seen.lock().unwrap().push((p.done_bytes, p.total_bytes));
        });
        let detector = catalog_file(CatalogItem::SpeechDetector);

        // Nothing on the computer: the model, then the speech detector.
        let empty = store(&[]);
        let all = library(
            Arc::clone(&empty),
            Arc::new(Disk::default()),
            Arc::new(Saved::default()),
        );
        let resolved = all
            .resolve(&options(NANO), true, Some(&on_progress), &|| false)
            .unwrap();
        let total = catalog_file(CatalogItem::Model(NANO)).size + detector.size;
        assert_eq!(
            *empty.downloaded.lock().unwrap(),
            [CatalogItem::Model(NANO), CatalogItem::SpeechDetector]
        );
        assert_eq!(progress.lock().unwrap().last(), Some(&(total, total)));
        assert_eq!(
            resolved.files.speech_detector,
            PathBuf::from("downloaded").join(detector.file_name)
        );

        // The model is there: only the speech detector.
        let with_model = store(&[CatalogItem::Model(NANO)]);
        let rest = library(
            Arc::clone(&with_model),
            Arc::new(Disk::default()),
            Arc::new(Saved::default()),
        );
        progress.lock().unwrap().clear();
        let resolved = rest
            .resolve(&options(NANO), true, Some(&on_progress), &|| false)
            .unwrap();
        assert_eq!(
            *with_model.downloaded.lock().unwrap(),
            [CatalogItem::SpeechDetector]
        );
        assert_eq!(*progress.lock().unwrap(), [(detector.size, detector.size)]);
        assert_eq!(resolved.files.model, in_store(CatalogItem::Model(NANO)));
    }

    #[test]
    fn a_search_remembers_and_saves_the_files_it_finds() {
        let model = PathBuf::from("picked/renamed.bin");
        let detector = PathBuf::from("picked/sub/detector.bin");
        let hashed = |path: &PathBuf, item| HashedFile {
            path: path.clone(),
            blake3: catalog_file(item).blake3.into(),
        };
        let disk = Arc::new(Disk {
            existing: Mutex::new(HashSet::from([model.clone(), detector.clone()])),
            found: vec![
                hashed(&model, CatalogItem::Model(NANO)),
                hashed(&detector, CatalogItem::SpeechDetector),
            ],
        });
        let saved = Arc::new(Saved::default());
        let library = library(store(&[]), disk, Arc::clone(&saved));

        let found = library.scan(Path::new("picked"), None, &|| false).unwrap();

        assert_eq!(
            found,
            [CatalogItem::Model(NANO), CatalogItem::SpeechDetector]
        );
        let locations = saved.locations.lock().unwrap().clone();
        assert_eq!(locations.cohere_nano, Some(model));
        assert_eq!(locations.speech_detector, Some(detector));
        let status = library.status();
        assert!(!status[0].present && status[1].present);
        assert!(library.ensure_available(&options(NANO), false).is_ok());
    }

    #[test]
    fn a_run_with_speaker_lines_asks_for_the_diarizer_and_downloads_it() {
        let held = store(&[CatalogItem::Model(NANO), CatalogItem::SpeechDetector]);
        let library = library(
            Arc::clone(&held),
            Arc::new(Disk::default()),
            Arc::new(Saved::default()),
        );

        assert!(
            library
                .resolve(&options(NANO), false, None, &|| false)
                .unwrap()
                .files
                .diarizer
                .is_none()
        );
        let error = library
            .resolve(&with_speaker_lines(NANO), false, None, &|| false)
            .unwrap_err();
        assert!(matches!(
            error.rule::<ModelError>(),
            Some(ModelError::Missing(CatalogItem::Diarizer))
        ));
        assert_eq!(
            library.missing_bytes(CatalogItem::Diarizer),
            Some(catalog_file(CatalogItem::Diarizer).size)
        );

        let resolved = library
            .resolve(&with_speaker_lines(NANO), true, None, &|| false)
            .unwrap();
        assert_eq!(*held.downloaded.lock().unwrap(), [CatalogItem::Diarizer]);
        assert_eq!(
            resolved.files.diarizer,
            Some(PathBuf::from("downloaded").join(catalog_file(CatalogItem::Diarizer).file_name))
        );
    }

    #[test]
    fn downloading_a_model_leaves_the_diarizer_to_the_runs_that_need_it() {
        let empty = store(&[]);
        let library = library(
            Arc::clone(&empty),
            Arc::new(Disk::default()),
            Arc::new(Saved::default()),
        );

        let outcome = library.run(&ModelJob::Download(NANO), None, &|| false);

        assert!(matches!(outcome, ModelJobOutcome::Downloaded(NANO)));
        assert_eq!(
            *empty.downloaded.lock().unwrap(),
            [CatalogItem::Model(NANO), CatalogItem::SpeechDetector]
        );
    }
}
