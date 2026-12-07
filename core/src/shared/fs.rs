//! Files written so that a crash or a power cut leaves either the old contents
//! or the new ones, never a truncated file.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Writes `data` to `path` through a `.tmp` sibling: the data reaches the disk
/// before the rename that puts it in place, and the rename replaces the old
/// file in one step on every platform.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = tmp_sibling_path(path);
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(data)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path)
}

/// Copies `from` to `to` and waits until the copy is on disk. One handle,
/// opened for writing, does both: on Windows a handle opened only for reading
/// cannot flush (`FlushFileBuffers` needs write access). Fails with
/// `NotFound`, creating nothing, when `from` does not exist.
pub fn copy_to_disk(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut source = std::fs::File::open(from)?;
    let mut copy = std::fs::File::create(to)?;
    std::io::copy(&mut source, &mut copy)?;
    copy.sync_all()
}

/// The file `write_atomic` writes before the rename, left behind when it is
/// interrupted.
pub fn tmp_sibling_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_atomic_replaces_the_file_and_leaves_no_tmp() {
        let dir = std::env::temp_dir().join(format!(
            "qaptar-write-atomic-{}-{}",
            std::process::id(),
            crate::shared::kernel::logging::now_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("state.json");
        std::fs::write(&path, "old").unwrap();

        write_atomic(&path, b"new").unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(tmp_sibling_path(&path), dir.join("state.json.tmp"));
        assert!(!tmp_sibling_path(&path).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn copy_to_disk_copies_and_creates_nothing_from_a_missing_file() {
        let dir = std::env::temp_dir().join(format!(
            "qaptar-copy-to-disk-{}-{}",
            std::process::id(),
            crate::shared::kernel::logging::now_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let from = dir.join("run.json");
        std::fs::write(&from, "checkpoint").unwrap();

        copy_to_disk(&from, &dir.join("copy.json")).unwrap();
        let missing = copy_to_disk(&dir.join("none.json"), &dir.join("none-copy.json"));

        assert_eq!(
            std::fs::read_to_string(dir.join("copy.json")).unwrap(),
            "checkpoint"
        );
        assert_eq!(missing.unwrap_err().kind(), std::io::ErrorKind::NotFound);
        assert!(!dir.join("none-copy.json").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
