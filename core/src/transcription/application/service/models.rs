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
    CATALOG, ModelError, TranscriptionModel, catalog_model, catalog_sizes, match_models,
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

    /// Fails with `ModelError::Missing` when the model is not on the
    /// computer and the user has not agreed to download it.
    pub(super) fn ensure_available(
        &self,
        model: TranscriptionModel,
        allow_download: bool,
    ) -> AppResult<()> {
        if allow_download || self.locate(model).is_some() {
            Ok(())
        } else {
            Err(AppError::from_rule(ModelError::Missing(model)))
        }
    }

    /// Where the model's file is: where it was found, else the store.
    /// Neither hashes nor uses the network.
    fn locate(&self, model: TranscriptionModel) -> Option<PathBuf> {
        let entry = catalog_model(model);
        let found = self.locations.lock().unwrap().get(model).cloned();
        found
            .filter(|path| self.files.has_file(path, entry.size))
            .or_else(|| self.store.find(entry))
    }

    pub(super) fn status(&self) -> Vec<ModelStatus> {
        CATALOG
            .iter()
            .map(|entry| ModelStatus {
                model: entry.model,
                total_bytes: entry.size,
                present: self.locate(entry.model).is_some(),
            })
            .collect()
    }

    /// The model, where it is, or downloaded when the user agreed to.
    pub(super) fn resolve(
        &self,
        model: TranscriptionModel,
        allow_download: bool,
        on_progress: Option<&OnModelProgress>,
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<ResolvedModel> {
        let path = match self.locate(model) {
            Some(path) => path,
            None if allow_download => self.download(model, on_progress, should_cancel)?,
            None => return Err(AppError::from_rule(ModelError::Missing(model))),
        };
        Ok(ResolvedModel { model, path })
    }

    fn download(
        &self,
        model: TranscriptionModel,
        on_progress: Option<&OnModelProgress>,
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<PathBuf> {
        let entry = catalog_model(model);
        let mut progress = Progress::new(on_progress);
        self.store.download(
            entry,
            &mut |bytes| progress.report(bytes, entry.size),
            should_cancel,
        )
    }

    /// Looks for the models' files under `dir`, and remembers the ones found.
    fn scan(
        &self,
        dir: &Path,
        on_progress: Option<&OnModelProgress>,
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<Vec<TranscriptionModel>> {
        let mut progress = Progress::new(on_progress);
        let hashed = self.files.hash_files(
            dir,
            &catalog_sizes(),
            &mut |done, total| progress.report(done, total),
            should_cancel,
        )?;
        let found = match_models(&hashed);
        if !found.is_empty() {
            let mut locations = self.locations.lock().unwrap();
            for (model, path) in &found {
                locations.set(*model, path.clone());
            }
            if let Some(saved) = &self.saved {
                saved.save(&locations)?;
            }
        }
        Ok(found.into_iter().map(|(model, _)| model).collect())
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

    /// Downloads a model, or looks for the models in a folder, in the
    /// background; `cancel` stops it.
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
            let result = match &job {
                ModelJob::Download(model) => library
                    .download(*model, on_progress.as_ref(), &should_cancel)
                    .map(|_| ModelJobOutcome::Downloaded(*model)),
                ModelJob::Scan(dir) => library
                    .scan(dir, on_progress.as_ref(), &should_cancel)
                    .map(ModelJobOutcome::Found),
            };
            let outcome = match result {
                Ok(outcome) => outcome,
                Err(AppError::Cancelled { .. }) => ModelJobOutcome::Cancelled,
                Err(error) => ModelJobOutcome::Failed(Arc::new(error)),
            };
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
    use crate::transcription::domain::{CatalogModel, HashedFile};

    struct Store {
        has_model: bool,
    }

    impl ModelStorePort for Store {
        fn find(&self, model: &CatalogModel) -> Option<PathBuf> {
            self.has_model
                .then(|| PathBuf::from("store").join(model.file_name))
        }

        fn download(
            &self,
            _model: &CatalogModel,
            _on_bytes: &mut dyn FnMut(u64),
            _should_cancel: &dyn Fn() -> bool,
        ) -> AppResult<PathBuf> {
            unreachable!("these tests never download")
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

    fn library(store_has_model: bool, disk: Arc<Disk>, saved: Arc<Saved>) -> ModelLibrary {
        ModelLibrary::new(
            Arc::new(Store {
                has_model: store_has_model,
            }),
            disk,
            Some(saved),
        )
    }

    const COHERE: TranscriptionModel = TranscriptionModel::Cohere;

    #[test]
    fn a_found_file_comes_before_the_store_and_a_gone_one_falls_back_to_it() {
        let found = PathBuf::from("found/cohere.gguf");
        let disk = Arc::new(Disk::default());
        disk.existing.lock().unwrap().insert(found.clone());
        let saved = Arc::new(Saved::default());
        saved.locations.lock().unwrap().cohere = Some(found.clone());
        let library = library(true, Arc::clone(&disk), saved);
        let resolve = || {
            library
                .resolve(COHERE, false, None, &|| false)
                .unwrap()
                .path
        };

        assert_eq!(resolve(), found);

        disk.existing.lock().unwrap().clear();
        assert_eq!(
            resolve(),
            PathBuf::from("store").join(catalog_model(COHERE).file_name)
        );
    }

    #[test]
    fn without_the_model_the_job_asks_before_downloading() {
        let library = library(false, Arc::new(Disk::default()), Arc::new(Saved::default()));

        let error = library.resolve(COHERE, false, None, &|| false).unwrap_err();

        assert!(matches!(
            error.rule::<ModelError>(),
            Some(ModelError::Missing(TranscriptionModel::Cohere))
        ));
        assert!(library.ensure_available(COHERE, true).is_ok());
        assert!(library.status().iter().all(|status| !status.present));
    }

    #[test]
    fn a_search_remembers_and_saves_the_models_it_finds() {
        let picked = PathBuf::from("picked/renamed.bin");
        let disk = Arc::new(Disk {
            existing: Mutex::new(HashSet::from([picked.clone()])),
            found: vec![HashedFile {
                path: picked.clone(),
                blake3: catalog_model(TranscriptionModel::Parakeet).blake3.into(),
            }],
        });
        let saved = Arc::new(Saved::default());
        let library = library(false, disk, Arc::clone(&saved));

        let models = library.scan(Path::new("picked"), None, &|| false).unwrap();

        assert_eq!(models, vec![TranscriptionModel::Parakeet]);
        assert_eq!(saved.locations.lock().unwrap().parakeet, Some(picked));
        let status = library.status();
        assert!(!status[0].present && status[1].present);
    }
}
