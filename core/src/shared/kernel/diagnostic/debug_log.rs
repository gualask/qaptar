use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

struct DebugFile {
    file: File,
}

static FILE: OnceLock<Mutex<Option<DebugFile>>> = OnceLock::new();
static ENABLED: AtomicBool = AtomicBool::new(false);

fn lock_file() -> &'static Mutex<Option<DebugFile>> {
    FILE.get_or_init(|| Mutex::new(None))
}

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::SeqCst);
    if !enabled {
        stop_session();
    }
}

pub fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn stop_session() {
    let mut guard = lock_file().lock().unwrap();
    *guard = None;
}

fn set_file_path(path: Option<PathBuf>) {
    if !is_enabled() {
        return;
    }

    let mut guard = lock_file().lock().unwrap();
    *guard = None;

    let Some(path) = path else {
        return;
    };

    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    if let Ok(file) = File::create(&path) {
        *guard = Some(DebugFile { file });
    }
}

fn now_unix_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn write_escaped_value(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
}

pub fn event_at(
    ts_ms: u64,
    level: &str,
    component: &str,
    msg: impl AsRef<str>,
    fields: &[(&str, &str)],
) {
    if !is_enabled() {
        return;
    }

    let mut line = String::new();
    line.push_str("ts_ms=");
    line.push_str(&ts_ms.to_string());

    line.push_str(" level=");
    line.push_str(level);

    line.push_str(" component=");
    write_escaped_value(&mut line, component);

    line.push_str(" msg=");
    write_escaped_value(&mut line, msg.as_ref());

    for (key, value) in fields {
        line.push(' ');
        line.push_str(key);
        line.push('=');
        write_escaped_value(&mut line, value);
    }

    let mut guard = lock_file().lock().unwrap();
    let Some(file) = guard.as_mut() else {
        return;
    };

    let _ = writeln!(file.file, "{line}");
    let _ = file.file.flush();
}

pub fn event(level: &str, component: &str, msg: impl AsRef<str>, fields: &[(&str, &str)]) {
    let ts_ms = now_unix_ms();
    event_at(ts_ms, level, component, msg, fields);
}

fn wav_path_to_debug_path(wav_path: impl AsRef<Path>) -> PathBuf {
    let mut p = wav_path.as_ref().to_path_buf();
    p.set_extension("log");
    p
}

pub fn start_session_for_wav(wav_path: impl AsRef<Path>) {
    if !is_enabled() {
        return;
    }

    let wav_path = wav_path.as_ref();
    let log_path = wav_path_to_debug_path(wav_path);
    set_file_path(Some(log_path));

    let wav_path_s = wav_path.display().to_string();
    let app_version = env!("CARGO_PKG_VERSION");
    event(
        "info",
        "session",
        "start",
        &[("wav_path", &wav_path_s), ("app_version", app_version)],
    );
}
