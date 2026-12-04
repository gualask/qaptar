use crate::shared::kernel::error::{AppError, AppResult};

pub fn normalize_dir_for_display(path: std::path::PathBuf) -> std::path::PathBuf {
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

pub fn resolve_output_dir_or_default(out_dir: Option<String>) -> AppResult<std::path::PathBuf> {
    let out_dir = out_dir.unwrap_or_default();
    let out_dir = if out_dir.trim().is_empty() {
        std::env::temp_dir().join("qaptar")
    } else {
        std::path::PathBuf::from(out_dir)
    };
    std::fs::create_dir_all(&out_dir)
        .map_err(|e| AppError::io_path("create out_dir", &out_dir, e))?;
    Ok(normalize_dir_for_display(out_dir))
}

pub fn normalize_optional_output_dir(
    output_dir: Option<String>,
) -> AppResult<Option<std::path::PathBuf>> {
    let output_dir = output_dir.unwrap_or_default();
    if output_dir.trim().is_empty() {
        return Ok(None);
    }

    let p = std::path::PathBuf::from(output_dir);
    std::fs::create_dir_all(&p).map_err(|e| AppError::io_path("create output dir", &p, e))?;
    Ok(Some(normalize_dir_for_display(p)))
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
