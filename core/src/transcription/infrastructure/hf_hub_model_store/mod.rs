//! Keeps the models in the Hugging Face cache: finds their files there
//! without the network, and downloads there only the ones missing, resuming
//! a download left unfinished.

mod cache;
mod hub;

use std::path::{Path, PathBuf};

use self::cache::{HubCache, create_parent};
use self::hub::Hub;
use super::model_files::{has_file, hash_file};
use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::ModelStorePort;
use crate::transcription::domain::{CatalogModel, ModelError};

pub struct HfHubModelStore {
    cache: HubCache,
    hub: Hub,
}

impl HfHubModelStore {
    /// `None` without a home folder to hold the cache.
    pub fn from_env() -> Option<Self> {
        Some(Self {
            cache: HubCache::from_env()?,
            hub: Hub::new(),
        })
    }

    fn path(&self, model: &CatalogModel) -> PathBuf {
        self.cache
            .repo(model.repo_id)
            .file(model.commit, model.file_name)
    }

    /// Downloads the file, checks it against the catalog, and only then puts
    /// it in the snapshot.
    fn download_file(
        &self,
        model: &CatalogModel,
        path: &Path,
        on_bytes: &mut dyn FnMut(u64),
        should_cancel: &dyn Fn() -> bool,
    ) -> Result<(), DownloadError> {
        let info = self
            .hub
            .info(model.repo_id, model.commit, model.file_name)?;
        if info.size != model.size {
            return Err(format!(
                "{} is {} bytes on the Hub, {} in the catalog",
                model.file_name, info.size, model.size
            )
            .into());
        }
        let partial = self.cache.repo(model.repo_id).partial(&info.etag);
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
            Some(hash) if hash != model.blake3 => {
                // Unusable: the next attempt starts over.
                let _ = std::fs::remove_file(&partial);
                return Err(format!("{} does not match the catalog", model.file_name).into());
            }
            Some(_) => {}
        }
        create_parent(path).map_err(|e| io(path, e))?;
        std::fs::rename(&partial, path).map_err(|e| io(path, e))?;
        Ok(())
    }
}

impl ModelStorePort for HfHubModelStore {
    fn find(&self, model: &CatalogModel) -> Option<PathBuf> {
        let path = self.path(model);
        has_file(&path, model.size).then_some(path)
    }

    fn download(
        &self,
        model: &CatalogModel,
        on_bytes: &mut dyn FnMut(u64),
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<PathBuf> {
        let path = self.path(model);
        if !has_file(&path, model.size) {
            self.download_file(model, &path, on_bytes, should_cancel)
                .map_err(|e| match e {
                    DownloadError::Cancelled => AppError::cancelled("model download cancelled"),
                    DownloadError::Failed(message) => {
                        AppError::from_rule(ModelError::Download(message))
                    }
                })?;
        }
        on_bytes(model.size);
        Ok(path)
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
