//! Reads the files on the computer to tell the model's among them.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::ModelFilesPort;
use crate::transcription::domain::HashedFile;

pub struct FsModelFiles;

impl ModelFilesPort for FsModelFiles {
    fn has_file(&self, path: &Path, size: u64) -> bool {
        has_file(path, size)
    }

    fn hash_files(
        &self,
        dir: &Path,
        sizes: &[u64],
        on_bytes: &mut dyn FnMut(u64, u64),
        should_cancel: &dyn Fn() -> bool,
    ) -> AppResult<Vec<HashedFile>> {
        let cancelled = || AppError::cancelled("folder search cancelled");
        let mut candidates = Vec::new();
        if !collect(dir, sizes, &mut candidates, should_cancel) {
            return Err(cancelled());
        }
        // A file reached by more than one path, as the links of the Hugging
        // Face cache are, is read once.
        let mut unique: HashMap<PathBuf, u64> = HashMap::new();
        for (_, real, size) in &candidates {
            unique.insert(real.clone(), *size);
        }
        let total = unique.values().sum();
        let mut done = 0;
        on_bytes(done, total);
        let mut hashes = HashMap::new();
        for (real, size) in unique {
            let start = done;
            let hash = hash_file(
                &real,
                &mut |bytes| on_bytes(start + bytes, total),
                should_cancel,
            );
            match hash {
                Ok(Some(hash)) => {
                    hashes.insert(real, hash);
                }
                Ok(None) => return Err(cancelled()),
                // Unreadable: it cannot be the model's.
                Err(_) => {}
            }
            done = start + size;
            on_bytes(done, total);
        }
        Ok(candidates
            .into_iter()
            .filter_map(|(path, real, _)| {
                Some(HashedFile {
                    blake3: hashes.get(&real)?.clone(),
                    path,
                })
            })
            .collect())
    }
}

pub fn has_file(path: &Path, size: u64) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() == size)
}

/// The blake3 hash of the file in hex, or `None` once `should_cancel` says
/// so; `on_bytes` gets the bytes read so far.
pub fn hash_file(
    path: &Path,
    on_bytes: &mut dyn FnMut(u64),
    should_cancel: &dyn Fn() -> bool,
) -> io::Result<Option<String>> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut read_so_far = 0;
    loop {
        if should_cancel() {
            return Ok(None);
        }
        let read = file.read(&mut buf)?;
        if read == 0 {
            return Ok(Some(hasher.finalize().to_hex().to_string()));
        }
        hasher.update(&buf[..read]);
        read_so_far += read as u64;
        on_bytes(read_so_far);
    }
}

/// Adds the files under `dir` whose size is in `sizes`, with the file each
/// path leads to; `false` once `should_cancel` says so. Folders that cannot
/// be read are skipped, and links to folders are not followed, so that a
/// link cannot lead the walk in a loop.
fn collect(
    dir: &Path,
    sizes: &[u64],
    out: &mut Vec<(PathBuf, PathBuf, u64)>,
    should_cancel: &dyn Fn() -> bool,
) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return true;
    };
    for entry in entries.flatten() {
        if should_cancel() {
            return false;
        }
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if !collect(&path, sizes, out, should_cancel) {
                return false;
            }
            continue;
        }
        // Follows a link to a file.
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if meta.is_file()
            && sizes.contains(&meta.len())
            && let Ok(real) = std::fs::canonicalize(&path)
        {
            out.push((path, real, meta.len()));
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "qaptar-model-files-{name}-{}-{}",
            std::process::id(),
            crate::shared::kernel::logging::now_ms()
        ));
        std::fs::create_dir_all(dir.join("deep/deeper")).unwrap();
        dir
    }

    fn hash_of(bytes: &[u8]) -> String {
        blake3::hash(bytes).to_hex().to_string()
    }

    #[test]
    fn only_files_of_the_asked_sizes_are_hashed_in_every_subfolder() {
        let dir = temp_dir("sizes");
        std::fs::write(dir.join("a.bin"), b"four").unwrap();
        std::fs::write(dir.join("deep/deeper/b.bin"), b"seven!!").unwrap();
        std::fs::write(dir.join("deep/other.bin"), b"twelve bytes").unwrap();
        let mut last = (0, 0);

        let mut found = FsModelFiles
            .hash_files(
                &dir,
                &[4, 7],
                &mut |done, total| last = (done, total),
                &|| false,
            )
            .unwrap();
        found.sort_by(|a, b| a.path.cmp(&b.path));

        assert_eq!(found.len(), 2);
        assert_eq!(found[0].path, dir.join("a.bin"));
        assert_eq!(found[0].blake3, hash_of(b"four"));
        assert_eq!(found[1].path, dir.join("deep/deeper/b.bin"));
        assert_eq!(found[1].blake3, hash_of(b"seven!!"));
        assert_eq!(last, (11, 11));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_file_keeps_its_own_path_and_is_read_once() {
        let dir = temp_dir("links");
        std::fs::write(dir.join("deep/blob"), b"four").unwrap();
        std::os::unix::fs::symlink(dir.join("deep/blob"), dir.join("named.onnx")).unwrap();
        std::os::unix::fs::symlink(&dir, dir.join("deep/loop")).unwrap();
        let mut total = 0;

        let found = FsModelFiles
            .hash_files(&dir, &[4], &mut |_, all| total = all, &|| false)
            .unwrap();

        let mut paths: Vec<_> = found.iter().map(|file| file.path.clone()).collect();
        paths.sort();
        assert_eq!(paths, vec![dir.join("deep/blob"), dir.join("named.onnx")]);
        assert_eq!(total, 4);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_cancelled_search_fails_as_cancelled() {
        let dir = temp_dir("cancel");
        std::fs::write(dir.join("a.bin"), b"four").unwrap();

        let result = FsModelFiles.hash_files(&dir, &[4], &mut |_, _| {}, &|| true);

        assert!(matches!(result, Err(AppError::Cancelled { .. })));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
