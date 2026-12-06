//! The model's variants: where their files are, and the jobs that download
//! them or find them in a folder. One job at a time, transcription included.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    HardwareProbePort, ModelFilesPort, ModelLocations, ModelLocationsPort, ModelStorePort,
    ResolvedModel, ResolvedParakeetTdtModel,
};
use crate::transcription::application::service::state::{Inner, TranscriptionJob};
use crate::transcription::application::types::{
    ModelJob, ModelJobOutcome, ModelJobRequest, ModelProgress, ModelStatus, OnModelProgress,
    TranscriptionState,
};
use crate::transcription::domain::{
    MODEL_COMMIT, MODEL_REPO_ID, MODEL_VARIANTS, ModelError, ParakeetModelFiles,
    ParakeetResolvedPrecision, TranscriptionOptions, catalog_sizes, is_catalog_model,
    match_variants, model_variant, resolve_parakeet_choice,
};

use super::TranscriptionService;

pub(super) struct ModelLibrary {
    store: Arc<dyn ModelStorePort>,
    files: Arc<dyn ModelFilesPort>,
    hardware: Arc<dyn HardwareProbePort>,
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
        hardware: Arc<dyn HardwareProbePort>,
        saved: Option<Arc<dyn ModelLocationsPort>>,
    ) -> Self {
        let locations = saved.as_ref().map(|saved| saved.load()).unwrap_or_default();
        Self {
            store,
            files,
            hardware,
            saved,
            locations: Mutex::new(locations),
        }
    }

    /// The variant a run's options ask for. A run saved with `Auto` picks
    /// the variant it picked before.
    pub(super) fn precision_for(
        &self,
        options: &TranscriptionOptions,
    ) -> AppResult<ParakeetResolvedPrecision> {
        if !is_catalog_model(&options.model) {
            return Err(AppError::invalid_input(format!(
                "unsupported transcription model: {}",
                options.model.repo_id
            )));
        }
        let tuning = &options.parakeet_tdt;
        Ok(resolve_parakeet_choice(
            tuning.encoder_backend,
            tuning.precision_override,
            &self.hardware.capabilities(),
        )
        .precision)
    }

    /// Fails with `ModelError::Missing` when the run's variant is not on the
    /// computer and the user has not agreed to download it.
    pub(super) fn ensure_available(
        &self,
        options: &TranscriptionOptions,
        allow_download: bool,
    ) -> AppResult<()> {
        let precision = self.precision_for(options)?;
        if allow_download || self.locate(precision).is_some() {
            Ok(())
        } else {
            Err(AppError::from_rule(ModelError::Missing(precision)))
        }
    }

    /// Where the variant's files are: where they were found, else the
    /// store. Neither hashes nor uses the network.
    fn locate(&self, precision: ParakeetResolvedPrecision) -> Option<ParakeetModelFiles> {
        let variant = model_variant(precision);
        let found = slot(&self.locations.lock().unwrap(), precision).clone();
        found
            .filter(|files| {
                variant
                    .files
                    .iter()
                    .all(|file| self.files.has_file(&files.path(file), file.size))
            })
            .or_else(|| self.store.find(variant))
    }

    pub(super) fn status(&self) -> Vec<ModelStatus> {
        MODEL_VARIANTS
            .iter()
            .map(|variant| ModelStatus {
                precision: variant.precision,
                total_bytes: variant.total_size(),
                present: self.locate(variant.precision).is_some(),
            })
            .collect()
    }

    /// The model of a job's options: where it is, or downloaded when the
    /// user agreed to.
    pub(super) fn resolve(
        &self,
        options: &TranscriptionOptions,
        allow_download: bool,
        on_progress: Option<&OnModelProgress>,
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<ResolvedModel> {
        let precision = self.precision_for(options)?;
        let files = match self.locate(precision) {
            Some(files) => files,
            None if allow_download => self.download(precision, on_progress, should_cancel)?,
            None => return Err(AppError::from_rule(ModelError::Missing(precision))),
        };
        Ok(ResolvedModel::ParakeetTdt(ResolvedParakeetTdtModel {
            repo_id: MODEL_REPO_ID.to_string(),
            revision: MODEL_COMMIT.to_string(),
            encoder_model_path: files.encoder,
            decoder_joint_model_path: files.decoder,
            vocab_txt_path: files.vocab,
        }))
    }

    fn download(
        &self,
        precision: ParakeetResolvedPrecision,
        on_progress: Option<&OnModelProgress>,
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<ParakeetModelFiles> {
        let variant = model_variant(precision);
        let mut progress = Progress::new(on_progress);
        let total = variant.total_size();
        self.store.download(
            variant,
            &mut |bytes| progress.report(bytes, total),
            should_cancel,
        )
    }

    /// Looks for the model's files under `dir`, and remembers the variants
    /// it holds whole.
    fn scan(
        &self,
        dir: &Path,
        on_progress: Option<&OnModelProgress>,
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<Vec<ParakeetResolvedPrecision>> {
        let mut progress = Progress::new(on_progress);
        let hashed = self.files.hash_files(
            dir,
            &catalog_sizes(),
            &mut |done, total| progress.report(done, total),
            should_cancel,
        )?;
        let found = match_variants(&hashed);
        if !found.is_empty() {
            let mut locations = self.locations.lock().unwrap();
            for (precision, files) in &found {
                *slot_mut(&mut locations, *precision) = Some(files.clone());
            }
            if let Some(saved) = &self.saved {
                saved.save(&locations)?;
            }
        }
        Ok(found.into_iter().map(|(precision, _)| precision).collect())
    }
}

fn slot(
    locations: &ModelLocations,
    precision: ParakeetResolvedPrecision,
) -> &Option<ParakeetModelFiles> {
    match precision {
        ParakeetResolvedPrecision::Balanced => &locations.balanced,
        ParakeetResolvedPrecision::Quality => &locations.quality,
    }
}

fn slot_mut(
    locations: &mut ModelLocations,
    precision: ParakeetResolvedPrecision,
) -> &mut Option<ParakeetModelFiles> {
    match precision {
        ParakeetResolvedPrecision::Balanced => &mut locations.balanced,
        ParakeetResolvedPrecision::Quality => &mut locations.quality,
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
    /// Each variant of the model and whether it is on the computer.
    pub fn model_status(&self) -> Vec<ModelStatus> {
        self.models.status()
    }

    /// Downloads a variant, or looks for the model in a folder, in the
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
                ModelJob::Download(precision) => TranscriptionState::Downloading {
                    precision: *precision,
                },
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
                ModelJob::Download(precision) => library
                    .download(*precision, on_progress.as_ref(), &should_cancel)
                    .map(|_| ModelJobOutcome::Downloaded(*precision)),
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
    use std::path::PathBuf;

    use super::*;
    use crate::transcription::application::preferences::TranscriptionDefaults;
    use crate::transcription::domain::{
        ArchKind, HardwareCapabilities, HashedFile, ModelVariant, OsKind,
    };

    struct Store {
        has_model: bool,
    }

    impl ModelStorePort for Store {
        fn find(&self, _variant: &ModelVariant) -> Option<ParakeetModelFiles> {
            self.has_model.then(|| files("store"))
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

    struct Hardware;

    impl HardwareProbePort for Hardware {
        fn capabilities(&self) -> HardwareCapabilities {
            HardwareCapabilities {
                os: OsKind::MacOs,
                arch: ArchKind::Aarch64,
                has_avx2: false,
                has_avx_vnni: false,
                has_avx512_vnni: false,
                apple_silicon: true,
            }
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

    fn files(dir: &str) -> ParakeetModelFiles {
        ParakeetModelFiles {
            encoder: PathBuf::from(dir).join("encoder"),
            decoder: PathBuf::from(dir).join("decoder"),
            vocab: PathBuf::from(dir).join("vocab"),
        }
    }

    fn library(store_has_model: bool, disk: Arc<Disk>, saved: Arc<Saved>) -> ModelLibrary {
        ModelLibrary::new(
            Arc::new(Store {
                has_model: store_has_model,
            }),
            disk,
            Arc::new(Hardware),
            Some(saved),
        )
    }

    fn encoder_of(model: ResolvedModel) -> PathBuf {
        let ResolvedModel::ParakeetTdt(model) = model;
        model.encoder_model_path
    }

    fn balanced_options() -> TranscriptionOptions {
        TranscriptionDefaults::default().to_options()
    }

    #[test]
    fn found_files_come_before_the_store_and_gone_ones_fall_back_to_it() {
        let found = files("found");
        let disk = Arc::new(Disk::default());
        let balanced = model_variant(ParakeetResolvedPrecision::Balanced);
        disk.existing
            .lock()
            .unwrap()
            .extend(balanced.files.iter().map(|file| found.path(file)));
        let saved = Arc::new(Saved::default());
        saved.locations.lock().unwrap().balanced = Some(found);
        let library = library(true, Arc::clone(&disk), saved);
        let never = || false;
        let resolve = || library.resolve(&balanced_options(), false, None, &never);

        assert_eq!(
            encoder_of(resolve().unwrap()),
            PathBuf::from("found/encoder")
        );

        disk.existing.lock().unwrap().clear();
        assert_eq!(
            encoder_of(resolve().unwrap()),
            PathBuf::from("store/encoder")
        );
    }

    #[test]
    fn without_the_model_the_job_asks_before_downloading() {
        let library = library(false, Arc::new(Disk::default()), Arc::new(Saved::default()));

        let error = library
            .resolve(&balanced_options(), false, None, &|| false)
            .unwrap_err();

        assert!(matches!(
            error.rule::<ModelError>(),
            Some(ModelError::Missing(ParakeetResolvedPrecision::Balanced))
        ));
        assert!(library.status().iter().all(|status| !status.present));
    }

    #[test]
    fn a_run_saved_with_auto_keeps_the_variant_it_picked() {
        let library = library(true, Arc::new(Disk::default()), Arc::new(Saved::default()));
        let mut options = balanced_options();
        options.parakeet_tdt.precision_override =
            crate::transcription::domain::ParakeetPrecisionOverride::Auto;

        assert_eq!(
            library.precision_for(&options).unwrap(),
            ParakeetResolvedPrecision::Quality
        );
    }

    #[test]
    fn a_search_remembers_and_saves_the_variants_it_finds() {
        let balanced = model_variant(ParakeetResolvedPrecision::Balanced);
        let found: Vec<HashedFile> = balanced
            .files
            .iter()
            .map(|file| HashedFile {
                path: PathBuf::from("picked").join(file.name),
                blake3: file.blake3.to_string(),
            })
            .collect();
        let disk = Arc::new(Disk {
            existing: Mutex::new(found.iter().map(|file| file.path.clone()).collect()),
            found,
        });
        let saved = Arc::new(Saved::default());
        let library = library(false, disk, Arc::clone(&saved));

        let variants = library.scan(Path::new("picked"), None, &|| false).unwrap();

        assert_eq!(variants, vec![ParakeetResolvedPrecision::Balanced]);
        let remembered = saved.locations.lock().unwrap().balanced.clone().unwrap();
        assert_eq!(
            remembered.encoder,
            PathBuf::from("picked/encoder-model.int8.onnx")
        );
        let status = library.status();
        assert!(status[0].present && !status[1].present);
    }
}
