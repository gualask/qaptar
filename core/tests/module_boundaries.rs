//! The module boundaries of the core, checked on its source.
//!
//! Direction: shared < recording < transcription < wiring. Inside a module,
//! domain and application never name infrastructure, and the platform is
//! chosen only in infrastructure and in `wiring.rs`.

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
            let relative = relative(&root, &path);
            files.push((relative, std::fs::read_to_string(&path).unwrap()));
        }
    }
    assert!(!files.is_empty(), "no sources under src/{dir}");
    files
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/")
}

/// The code lines of `source`, without line comments.
fn code_lines(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source
        .lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.split("//").next().unwrap_or("")))
}

/// Each line of the files under `dir` that contains one of `names`.
fn naming(dir: &str, names: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, source) in sources(dir) {
        for (number, line) in code_lines(&source) {
            if names.iter().any(|name| line.contains(name)) {
                found.push(format!("src/{path}:{number}: {}", line.trim()));
            }
        }
    }
    found
}

#[test]
fn shared_code_names_no_module() {
    let found = naming(
        "shared",
        &["crate::recording", "crate::transcription", "crate::wiring"],
    );
    assert!(
        found.is_empty(),
        "shared names a module:\n{}",
        found.join("\n")
    );
}

#[test]
fn recording_does_not_name_transcription() {
    let found = naming("recording", &["crate::transcription", "crate::wiring"]);
    assert!(
        found.is_empty(),
        "recording names transcription:\n{}",
        found.join("\n")
    );
}

#[test]
fn transcription_does_not_name_the_wiring() {
    let found = naming("transcription", &["crate::wiring"]);
    assert!(
        found.is_empty(),
        "transcription names the wiring:\n{}",
        found.join("\n")
    );
}

#[test]
fn domain_and_application_do_not_name_infrastructure() {
    let mut found = Vec::new();
    for module in ["recording", "transcription"] {
        for layer in ["domain", "application"] {
            found.extend(naming(
                &format!("{module}/{layer}"),
                &["infrastructure::", "infrastructure;", "infrastructure}"],
            ));
        }
    }
    assert!(
        found.is_empty(),
        "an inner layer names infrastructure:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_platform_is_chosen_only_in_infrastructure_and_the_wiring() {
    let platform = ["windows", "unix", "target_os", "target_family", "macos"];
    let mut found = Vec::new();
    for (path, source) in sources("") {
        if path == "wiring.rs" || path.contains("/infrastructure/") {
            continue;
        }
        for (number, line) in code_lines(&source) {
            let is_cfg = line.contains("cfg(") || line.contains("cfg!(");
            if is_cfg && platform.iter().any(|name| line.contains(name)) {
                found.push(format!("src/{path}:{number}: {}", line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "platform cfg outside infrastructure and wiring.rs:\n{}",
        found.join("\n")
    );
}
