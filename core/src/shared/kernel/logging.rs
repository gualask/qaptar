use serde::Serialize;

pub const MAX_UI_LOG_ENTRIES: usize = 1000;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

impl LogLevel {
    /// The level as the diagnostic log writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub ts_ms: u64,
    pub level: LogLevel,
    pub message: String,
    pub path: Option<String>,
}

pub fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn push_bounded(logs: &mut Vec<LogEntry>, entry: LogEntry, max_entries: usize) {
    logs.push(entry);
    let max_entries = max_entries.max(1);
    if logs.len() <= max_entries {
        return;
    }
    let excess = logs.len().saturating_sub(max_entries);
    if excess > 0 {
        logs.drain(0..excess);
    }
}

pub trait AppLogStore {
    fn append_log_entry(&self, level: LogLevel, message: String, path: Option<String>) -> LogEntry;
}
