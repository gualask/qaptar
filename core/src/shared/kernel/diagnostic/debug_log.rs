use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

/// The logs with a session started, so turning the switch reaches them all.
static LOGS: Mutex<Vec<&'static DebugLog>> = Mutex::new(Vec::new());

/// Turns the diagnostic log on or off for every capability. Turned on, it
/// opens the file of each session already under way.
pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::SeqCst);
    let logs = LOGS.lock().unwrap().clone();
    for log in logs {
        let mut slot = log.slot.lock().unwrap();
        if enabled {
            open_file(&mut slot);
        } else {
            slot.file = None;
        }
    }
}

pub fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// The diagnostic log of one capability: it writes to the `.log` next to
/// the WAV of that capability's current job, so a recording and a
/// transcription running together each keep their own file.
pub struct DebugLog {
    slot: Mutex<Slot>,
}

/// The WAV of the session under way, remembered while the log is off, and
/// its file while the log is on.
#[derive(Default)]
struct Slot {
    wav: Option<PathBuf>,
    file: Option<File>,
}

impl DebugLog {
    pub const fn new() -> Self {
        Self {
            slot: Mutex::new(Slot {
                wav: None,
                file: None,
            }),
        }
    }

    /// Starts the session of `wav_path`, ending any earlier one of this log.
    pub fn start_session_for_wav(&'static self, wav_path: impl AsRef<Path>) {
        {
            let mut logs = LOGS.lock().unwrap();
            if !logs.iter().any(|log| std::ptr::eq(*log, self)) {
                logs.push(self);
            }
        }
        let mut slot = self.slot.lock().unwrap();
        start_slot(&mut slot, wav_path.as_ref(), is_enabled());
    }

    /// Writes how the session of `wav_path` ended and closes it, when it is
    /// still this log's session: a force-stopped recording may outlive it.
    pub fn end_session_for_wav(
        &self,
        wav_path: impl AsRef<Path>,
        level: &str,
        msg: &str,
        fields: &[(&str, &str)],
    ) {
        let line = format_line(now_unix_ms(), level, "session", msg, fields);
        end_slot(&mut self.slot.lock().unwrap(), wav_path.as_ref(), &line);
    }

    pub fn event(
        &self,
        level: &str,
        component: &str,
        msg: impl AsRef<str>,
        fields: &[(&str, &str)],
    ) {
        self.event_at(now_unix_ms(), level, component, msg, fields);
    }

    pub fn event_at(
        &self,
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
        write_line(&mut self.slot.lock().unwrap(), &line);
    }
}

impl Default for DebugLog {
    fn default() -> Self {
        Self::new()
    }
}

fn start_slot(slot: &mut Slot, wav_path: &Path, enabled: bool) {
    slot.file = None;
    slot.wav = Some(wav_path.to_path_buf());
    if enabled {
        open_file(slot);
    }
}

fn end_slot(slot: &mut Slot, wav_path: &Path, closing_line: &str) {
    if slot.wav.as_deref() == Some(wav_path) {
        write_line(slot, closing_line);
        *slot = Slot::default();
    }
}

/// Opens the session's file, if it has one and it is not open yet. Appends,
/// so a transcription keeps the log its recording left next to the same WAV.
fn open_file(slot: &mut Slot) {
    if slot.file.is_some() {
        return;
    }
    let Some(wav) = slot.wav.as_deref() else {
        return;
    };
    let path = wav_path_to_debug_path(wav);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    slot.file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok();
    let wav_path = wav.display().to_string();
    let line = format_line(
        now_unix_ms(),
        "info",
        "session",
        "start",
        &[
            ("wav_path", &wav_path),
            ("app_version", env!("CARGO_PKG_VERSION")),
        ],
    );
    write_line(slot, &line);
}

/// One write per line, so two sessions appending to the same file do not
/// split each other's lines.
fn write_line(slot: &mut Slot, line: &str) {
    if let Some(file) = slot.file.as_mut() {
        let _ = file.write_all(format!("{line}\n").as_bytes());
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

fn wav_path_to_debug_path(wav_path: impl AsRef<Path>) -> PathBuf {
    let mut p = wav_path.as_ref().to_path_buf();
    p.set_extension("log");
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("qaptar-debug-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// The file's lines, without the timestamps.
    fn read(wav: &Path) -> Vec<String> {
        std::fs::read_to_string(wav_path_to_debug_path(wav))
            .unwrap()
            .lines()
            .map(|line| match line.strip_prefix("ts_ms=") {
                Some(rest) => rest
                    .split_once(' ')
                    .map_or(rest, |(_, rest)| rest)
                    .to_string(),
                None => line.to_string(),
            })
            .collect()
    }

    fn start_line(wav: &Path) -> String {
        format!(
            "level=info component=\"session\" msg=\"start\" wav_path=\"{}\" app_version=\"{}\"",
            wav.display(),
            env!("CARGO_PKG_VERSION")
        )
    }

    #[test]
    fn overlapping_sessions_of_two_logs_keep_their_own_files() {
        let dir = temp_dir("overlap");
        let recording_wav = dir.join("recording.wav");
        let transcription_wav = dir.join("other.wav");
        let mut recording = Slot::default();
        let mut transcription = Slot::default();

        start_slot(&mut recording, &recording_wav, true);
        write_line(&mut recording, "capture 1");
        start_slot(&mut transcription, &transcription_wav, true);
        write_line(&mut recording, "capture 2");
        write_line(&mut transcription, "chunk");
        end_slot(
            &mut transcription,
            &transcription_wav,
            "transcription ended",
        );
        write_line(&mut recording, "capture 3");
        end_slot(&mut recording, &recording_wav, "recording ended");

        assert_eq!(
            read(&recording_wav),
            [
                start_line(&recording_wav),
                "capture 1".into(),
                "capture 2".into(),
                "capture 3".into(),
                "recording ended".into(),
            ]
        );
        assert_eq!(
            read(&transcription_wav),
            [
                start_line(&transcription_wav),
                "chunk".into(),
                "transcription ended".into(),
            ]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_session_started_while_off_opens_its_file_when_turned_on() {
        let dir = temp_dir("late");
        let wav = dir.join("late.wav");
        let mut slot = Slot::default();

        start_slot(&mut slot, &wav, false);
        write_line(&mut slot, "before");
        assert!(!wav_path_to_debug_path(&wav).exists());
        open_file(&mut slot);
        write_line(&mut slot, "after");
        end_slot(&mut slot, &wav, "ended");

        assert_eq!(
            read(&wav),
            [start_line(&wav), "after".into(), "ended".into()]
        );
        assert!(slot.wav.is_none() && slot.file.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_session_is_ended_only_by_its_wav_and_reopening_appends() {
        let dir = temp_dir("reopen");
        let wav = dir.join("recording.wav");
        let other = dir.join("other.wav");
        let mut slot = Slot::default();

        start_slot(&mut slot, &wav, true);
        write_line(&mut slot, "recording 1");
        end_slot(&mut slot, &other, "other ended");
        end_slot(&mut slot, &wav, "recording ended");
        start_slot(&mut slot, &wav, true);
        write_line(&mut slot, "transcription");

        assert_eq!(
            read(&wav),
            [
                start_line(&wav),
                "recording 1".into(),
                "recording ended".into(),
                start_line(&wav),
                "transcription".into(),
            ]
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
