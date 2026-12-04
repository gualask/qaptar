use std::path::{Path, PathBuf};

use crate::recording::application::ports::RecordingOutputPort;
use crate::shared::kernel::error::{AppError, AppResult};

fn normalize_dir_for_display(path: PathBuf) -> PathBuf {
    let canonical = std::fs::canonicalize(&path).unwrap_or(path);
    #[cfg(windows)]
    {
        let canonical = windows_expand_short_path(&canonical);
        // `canonicalize` can return `\\?\` extended-length paths; strip for nicer UX and ACL matching.
        let s = canonical.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return std::path::PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return std::path::PathBuf::from(rest.to_string());
        }
        return canonical;
    }
    #[cfg(not(windows))]
    {
        canonical
    }
}

pub struct FsRecordingOutput;

impl RecordingOutputPort for FsRecordingOutput {
    fn default_dir(&self) -> PathBuf {
        std::env::temp_dir().join("qaptar")
    }

    fn prepare_dir(&self, dir: &Path) -> AppResult<PathBuf> {
        std::fs::create_dir_all(dir).map_err(|e| AppError::io_path("create out_dir", dir, e))?;
        Ok(normalize_dir_for_display(dir.to_path_buf()))
    }

    fn is_taken(&self, path: &Path) -> bool {
        path.exists()
    }
}

#[cfg(windows)]
fn windows_expand_short_path(path: &std::path::Path) -> std::path::PathBuf {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    use windows::Win32::Storage::FileSystem::GetLongPathNameW;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // Query required length (includes NUL).
    let needed = unsafe { GetLongPathNameW(windows::core::PCWSTR(wide.as_ptr()), None) } as usize;
    if needed == 0 {
        return path.to_path_buf();
    }

    // `GetLongPathNameW` returns the length without the terminating NUL.
    let mut out = vec![0u16; needed + 1];
    let written =
        unsafe { GetLongPathNameW(windows::core::PCWSTR(wide.as_ptr()), Some(&mut out)) } as usize;
    if written == 0 {
        return path.to_path_buf();
    }
    out.truncate(written);
    std::path::PathBuf::from(std::ffi::OsString::from_wide(&out))
}
