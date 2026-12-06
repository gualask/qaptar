//! The Hugging Face cache, in the layout that hf-hub and the Python library
//! share: `models--{owner}--{name}/snapshots/{commit}/{file}` holds a
//! commit's files. A model any of them downloaded is found there and never
//! downloaded again.

use std::io;
use std::path::{Path, PathBuf};

pub struct HubCache {
    root: PathBuf,
}

impl HubCache {
    /// Where hf-hub and the Python library look: `HF_HUB_CACHE`, else
    /// `HF_HOME/hub`, else `~/.cache/huggingface/hub`.
    pub fn from_env() -> Option<Self> {
        let var = |name| std::env::var_os(name).filter(|value| !value.is_empty());
        let root = var("HF_HUB_CACHE").map(PathBuf::from).or_else(|| {
            var("HF_HOME")
                .map(|home| PathBuf::from(home).join("hub"))
                .or_else(|| std::env::home_dir().map(|home| home.join(".cache/huggingface/hub")))
        })?;
        Some(Self::new(root))
    }

    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn repo(&self, repo_id: &str) -> RepoCache {
        RepoCache {
            dir: self
                .root
                .join(format!("models--{}", repo_id.replace('/', "--"))),
        }
    }
}

pub struct RepoCache {
    dir: PathBuf,
}

impl RepoCache {
    pub fn file(&self, commit: &str, filename: &str) -> PathBuf {
        self.dir.join("snapshots").join(commit).join(filename)
    }

    /// Where a download of the blob `etag` grows until it is complete: the
    /// name the Python library resumes from too.
    pub fn partial(&self, etag: &str) -> PathBuf {
        self.dir.join("blobs").join(format!("{etag}.incomplete"))
    }
}

pub fn create_parent(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(parent) => std::fs::create_dir_all(parent),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMIT: &str = "8f23f0c03c8761650bdb5b40aaf3e40d2c15f1ce";

    fn temp_cache(name: &str) -> (PathBuf, RepoCache) {
        let root = std::env::temp_dir().join(format!(
            "qaptar-hub-cache-{name}-{}-{}",
            std::process::id(),
            crate::shared::kernel::logging::now_ms()
        ));
        let repo = HubCache::new(root.clone()).repo("owner/model");
        (root, repo)
    }

    #[test]
    fn files_live_in_the_layout_hf_hub_and_python_share() {
        let (root, repo) = temp_cache("layout");
        assert_eq!(
            repo.file(COMMIT, "vocab.txt"),
            root.join("models--owner--model/snapshots")
                .join(COMMIT)
                .join("vocab.txt")
        );
        assert_eq!(
            repo.partial("abc"),
            root.join("models--owner--model/blobs/abc.incomplete")
        );
    }
}
