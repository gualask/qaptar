//! Keeps the model in the Hugging Face cache: finds its files there without
//! the network, and downloads there only the ones missing, resuming a
//! download left unfinished.

mod cache;
mod hub;

use std::path::Path;

use self::cache::{HubCache, RepoCache, create_parent};
use self::hub::Hub;
use super::model_files::{has_file, hash_file};
use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::ModelStorePort;
use crate::transcription::domain::{
    CatalogFile, MODEL_COMMIT, MODEL_REPO_ID, ModelError, ModelFileRole, ModelVariant,
    ParakeetModelFiles,
};

pub struct HfHubModelStore {
    repo: RepoCache,
    hub: Hub,
}

impl HfHubModelStore {
    /// `None` without a home folder to hold the cache.
    pub fn from_env() -> Option<Self> {
        Some(Self {
            repo: HubCache::from_env()?.repo(MODEL_REPO_ID),
            hub: Hub::new(),
        })
    }

    fn files(&self, variant: &ModelVariant) -> ParakeetModelFiles {
        let path = |role| {
            let file = variant.files.iter().find(|file| file.role == role);
            self.repo
                .file(MODEL_COMMIT, file.map_or("", |file| file.name))
        };
        ParakeetModelFiles {
            encoder: path(ModelFileRole::Encoder),
            decoder: path(ModelFileRole::Decoder),
            vocab: path(ModelFileRole::Vocab),
        }
    }

    /// Downloads one file, checks it against the catalog, and only then
    /// puts it in the snapshot.
    fn download_file(
        &self,
        file: &CatalogFile,
        path: &Path,
        on_bytes: &mut dyn FnMut(u64),
        should_cancel: &dyn Fn() -> bool,
    ) -> Result<(), DownloadError> {
        let info = self.hub.info(MODEL_REPO_ID, MODEL_COMMIT, file.name)?;
        if info.size != file.size {
            return Err(format!(
                "{} is {} bytes on the Hub, {} in the catalog",
                file.name, info.size, file.size
            )
            .into());
        }
        let partial = self.repo.partial(&info.etag);
        create_parent(&partial).map_err(|e| io(&partial, e))?;
        self.hub
            .download(&info, &partial, on_bytes, should_cancel)
            .map_err(|e| match e {
                hub::Stop::Cancelled => DownloadError::Cancelled,
                hub::Stop::Failed(message) => DownloadError::Failed(message),
            })?;
        let hash = hash_file(&partial, &mut |_| {}, should_cancel).map_err(|e| io(&partial, e))?;
        match hash {
            None => return Err(DownloadError::Cancelled),
            Some(hash) if hash != file.blake3 => {
                // Unusable: the next attempt starts over.
                let _ = std::fs::remove_file(&partial);
                return Err(format!("{} does not match the catalog", file.name).into());
            }
            Some(_) => {}
        }
        create_parent(path).map_err(|e| io(path, e))?;
        std::fs::rename(&partial, path).map_err(|e| io(path, e))?;
        Ok(())
    }
}

impl ModelStorePort for HfHubModelStore {
    fn find(&self, variant: &ModelVariant) -> Option<ParakeetModelFiles> {
        let files = self.files(variant);
        variant
            .files
            .iter()
            .all(|file| has_file(&files.path(file), file.size))
            .then_some(files)
    }

    fn download(
        &self,
        variant: &ModelVariant,
        on_bytes: &mut dyn FnMut(u64),
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<ParakeetModelFiles> {
        let files = self.files(variant);
        let mut held = 0;
        for file in variant.files {
            let path = files.path(file);
            if !has_file(&path, file.size) {
                self.download_file(
                    file,
                    &path,
                    &mut |bytes| on_bytes(held + bytes),
                    should_cancel,
                )
                .map_err(|e| match e {
                    DownloadError::Cancelled => AppError::cancelled("model download cancelled"),
                    DownloadError::Failed(message) => {
                        AppError::from_rule(ModelError::Download(message))
                    }
                })?;
            }
            held += file.size;
            on_bytes(held);
        }
        Ok(files)
    }
}

enum DownloadError {
    Cancelled,
    Failed(String),
}

impl From<String> for DownloadError {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

fn io(path: &Path, error: std::io::Error) -> DownloadError {
    DownloadError::Failed(format!("{}: {error}", path.display()))
}
