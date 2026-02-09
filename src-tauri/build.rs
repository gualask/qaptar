fn main() {
    // `cargo-xwin` cross-compiles Windows/MSVC from a case-sensitive filesystem.
    // Some build scripts emit mixed-case `.lib` names (e.g. `PathCch.lib`, `DirectML.lib`),
    // while xwin ships them as `pathcch.lib` plus a fully-uppercased symlink (`PATHCCH.lib`).
    // Windows filesystems are case-insensitive, but Linux is not, so lld-link fails to open
    // the mixed-case names. Provide shims with the expected casing in OUT_DIR and add it to
    // the native link search path.
    fix_xwin_msvc_lib_case_shims();
    tauri_build::build()
}

fn fix_xwin_msvc_lib_case_shims() {
    let target = std::env::var("TARGET").unwrap_or_default();
    let host = std::env::var("HOST").unwrap_or_default();

    if !target.contains("windows-msvc") {
        return;
    }
    if host.contains("windows") {
        return;
    }

    let out_dir = match std::env::var("OUT_DIR") {
        Ok(v) => std::path::PathBuf::from(v),
        Err(_) => return,
    };

    let arch_dir = if target.starts_with("x86_64-") {
        "x86_64"
    } else if target.starts_with("aarch64-") {
        "arm64"
    } else {
        // Unknown arch; don't guess.
        return;
    };

    let home = match std::env::var("HOME") {
        Ok(v) => v,
        Err(_) => return,
    };

    let xwin_um = std::path::Path::new(&home)
        .join(".cache")
        .join("cargo-xwin")
        .join("xwin")
        .join("sdk")
        .join("lib")
        .join("um")
        .join(arch_dir);

    if !xwin_um.is_dir() {
        return;
    }

    let shim_dir = out_dir.join("xwin-link-shims");
    let _ = std::fs::create_dir_all(&shim_dir);

    for lib in ["PathCch.lib", "DirectML.lib"] {
        let dst = shim_dir.join(lib);
        if dst.exists() {
            continue;
        }

        let src = find_lib_any_case(&xwin_um, lib);
        let Some(src) = src else {
            continue;
        };

        let _ = create_link_or_copy(&src, &dst);
    }

    println!("cargo:rustc-link-search=native={}", shim_dir.display());
}

fn find_lib_any_case(dir: &std::path::Path, wanted: &str) -> Option<std::path::PathBuf> {
    // Try common casings without scanning the whole directory.
    let lower = wanted.to_ascii_lowercase();
    let upper = wanted.to_ascii_uppercase();

    for name in [wanted, upper.as_str(), lower.as_str()] {
        let p = dir.join(name);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

fn create_link_or_copy(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        // Best-effort cleanup in case of partial previous attempts.
        let _ = std::fs::remove_file(dst);
        symlink(src, dst)
    }

    #[cfg(not(unix))]
    {
        std::fs::copy(src, dst).map(|_| ())
    }
}
