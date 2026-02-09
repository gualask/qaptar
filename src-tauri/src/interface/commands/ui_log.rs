use crate::shared::logging::{AppLogStore, LogEntry, LogLevel};

pub(super) fn emit_log_entry(
    app: &tauri::AppHandle,
    emit: impl Fn(&tauri::AppHandle, LogEntry),
    source: &'static str,
    entry: LogEntry,
) {
    emit(app, entry.clone());

    if crate::shared::diagnostic::debug_log::is_enabled() {
        let lvl = match entry.level {
            LogLevel::Info => "info",
            LogLevel::Warn => "warn",
            LogLevel::Error => "error",
        };
        if let Some(p) = entry.path.as_deref() {
            crate::shared::diagnostic::debug_log::event_at(
                entry.ts_ms,
                lvl,
                source,
                &entry.message,
                &[("path", p)],
            );
        } else {
            crate::shared::diagnostic::debug_log::event_at(
                entry.ts_ms,
                lvl,
                source,
                &entry.message,
                &[],
            );
        }
    }
}

pub(super) fn append_and_emit_log(
    app: &tauri::AppHandle,
    store: &impl AppLogStore,
    emit: impl Fn(&tauri::AppHandle, LogEntry),
    source: &'static str,
    level: LogLevel,
    message: impl Into<String>,
    path: Option<String>,
) -> LogEntry {
    let entry = store.append_log_entry(level, message.into(), path);
    emit_log_entry(app, emit, source, entry.clone());

    entry
}
