//! The module boundaries of the shell, checked on its source.
//!
//! Direction: ui < recording < transcription < app. A module reaches the app,
//! and recording reaches transcription, only through its host trait. The
//! shell never names the core's infrastructure and never chooses a platform:
//! the core's capabilities say what the platform offers.

use std::path::Path;

/// Each `.rs` file under `dir`, with its path relative to `src/`.
fn sources(dir: &str) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut pending = vec![root.join(dir)];
    let mut files = Vec::new();
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            for entry in std::fs::read_dir(&path).unwrap() {
                pending.push(entry.unwrap().path());
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let relative = path
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            files.push((relative, std::fs::read_to_string(&path).unwrap()));
        }
    }
    assert!(!files.is_empty(), "no sources under src/{dir}");
    files
}

/// Each code line of the files under `dir` that contains one of `names`.
fn naming(dir: &str, names: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, source) in sources(dir) {
        for (index, line) in source.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if names.iter().any(|name| code.contains(name)) {
                found.push(format!("src/{path}:{}: {}", index + 1, line.trim()));
            }
        }
    }
    found
}

fn assert_none(found: Vec<String>, what: &str) {
    assert!(found.is_empty(), "{what}:\n{}", found.join("\n"));
}

#[test]
fn ui_names_no_module_and_not_the_app() {
    assert_none(
        naming(
            "ui",
            &["crate::app", "crate::recording", "crate::transcription"],
        ),
        "ui names a module or the app",
    );
}

#[test]
fn recording_reaches_transcription_and_the_app_only_through_its_host() {
    assert_none(
        naming(
            "recording",
            &["crate::app", "crate::transcription", "super::super::"],
        ),
        "recording names transcription or the app",
    );
}

#[test]
fn transcription_reaches_the_app_only_through_its_host() {
    assert_none(
        naming(
            "transcription",
            &["crate::app", "crate::recording", "super::super::"],
        ),
        "transcription names recording or the app",
    );
}

#[test]
fn the_shell_names_no_core_infrastructure() {
    assert_none(
        naming(
            "",
            &["infrastructure::", "infrastructure;", "infrastructure}"],
        ),
        "the shell names the core's infrastructure",
    );
}

#[test]
fn the_shell_chooses_no_platform() {
    let platform = ["windows", "unix", "target_os", "target_family", "macos"];
    let found = naming("", &["cfg(", "cfg!("])
        .into_iter()
        .filter(|line| platform.iter().any(|name| line.contains(name)))
        .collect();
    assert_none(found, "platform cfg in the shell");
}
