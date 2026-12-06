//! Files replaced whole, so that a crash or a power cut leaves either the old
//! contents or the new ones, never a truncated file.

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
}
