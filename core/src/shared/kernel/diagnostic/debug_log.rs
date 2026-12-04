use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// The open file, and the WAV whose session opened it.
struct DebugFile {
    file: File,
    wav: PathBuf,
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

fn stop_session() {
    let mut guard = lock_file().lock().unwrap();
    *guard = None;
}

/// Writes how the session of `wav_path` ended and closes it, when it is
/// still that WAV's: a recording and a transcription can overlap, and the
/// later one owns the file.
pub fn end_session_for_wav(
    wav_path: impl AsRef<Path>,
    level: &str,
    msg: &str,
    fields: &[(&str, &str)],
) {
    let line = format_line(now_unix_ms(), level, "session", msg, fields);
    end_for_wav(&mut lock_file().lock().unwrap(), wav_path.as_ref(), &line);
}

fn end_for_wav(slot: &mut Option<DebugFile>, wav_path: &Path, closing_line: &str) {
    if slot.as_ref().is_some_and(|file| file.wav == wav_path) {
        write_line(slot, closing_line);
        *slot = None;
    }
}

/// Appends, so a transcription keeps the log its recording left next to
/// the same WAV.
fn open_for_wav(slot: &mut Option<DebugFile>, wav_path: &Path) {
    let path = wav_path_to_debug_path(wav_path);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = OpenOptions::new().create(true).append(true).open(&path);
    *slot = file.ok().map(|file| DebugFile {
        file,
        wav: wav_path.to_path_buf(),
    });
}

fn write_line(slot: &mut Option<DebugFile>, line: &str) {
    if let Some(file) = slot.as_mut() {
        let _ = writeln!(file.file, "{line}");
        let _ = file.file.flush();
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
    let line = format_line(ts_ms, level, component, msg.as_ref(), fields);
    write_line(&mut lock_file().lock().unwrap(), &line);
}

fn format_line(
    ts_ms: u64,
    level: &str,
    component: &str,
    msg: &str,
    fields: &[(&str, &str)],
) -> String {
    let mut line = String::new();
    line.push_str("ts_ms=");
    line.push_str(&ts_ms.to_string());

    line.push_str(" level=");
    line.push_str(level);

    line.push_str(" component=");
    write_escaped_value(&mut line, component);

    line.push_str(" msg=");
    write_escaped_value(&mut line, msg);

    for (key, value) in fields {
        line.push(' ');
        line.push_str(key);
        line.push('=');
        write_escaped_value(&mut line, value);
    }
    line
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
    open_for_wav(&mut lock_file().lock().unwrap(), wav_path);

    let wav_path_s = wav_path.display().to_string();
    let app_version = env!("CARGO_PKG_VERSION");
    event(
        "info",
        "session",
        "start",
        &[("wav_path", &wav_path_s), ("app_version", app_version)],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_ended_only_by_its_wav_and_reopening_appends() {
        let dir = std::env::temp_dir().join(format!("qaptar-debug-log-{}", std::process::id()));
        let recording = dir.join("recording.wav");
        let transcription = dir.join("other.wav");
        let mut slot = None;

        open_for_wav(&mut slot, &recording);
        write_line(&mut slot, "recording 1");
        open_for_wav(&mut slot, &transcription);
        end_for_wav(&mut slot, &recording, "recording ended");
        write_line(&mut slot, "transcription");
        end_for_wav(&mut slot, &transcription, "transcription ended");
        assert!(slot.is_none());
        open_for_wav(&mut slot, &recording);
        write_line(&mut slot, "recording 2");
        end_for_wav(&mut slot, &recording, "recording ended");

        let read = |wav: &Path| std::fs::read_to_string(wav_path_to_debug_path(wav)).unwrap();
        assert_eq!(
            read(&recording),
            "recording 1\nrecording 2\nrecording ended\n"
        );
        assert_eq!(read(&transcription), "transcription\ntranscription ended\n");
        let _ = std::fs::remove_dir_all(dir);
    }
}
