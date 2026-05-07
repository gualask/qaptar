use tauri::{AppHandle, Emitter, Runtime};

use crate::domain::LevelMeterSample;
use crate::features::recording::RecordingState;
use crate::features::transcription::ports::ModelDownloadProgress;
use crate::features::transcription::{TranscriptionProgress, TranscriptionState};
use crate::shared::logging::LogEntry;

pub const EVENT_RECORDING_LOG: &str = "qaptar://recording-log";
pub const EVENT_RECORDING_LOGS_SNAPSHOT: &str = "qaptar://recording-logs-snapshot";
pub const EVENT_RECORDING_STATE: &str = "qaptar://recording-state";
pub const EVENT_LEVEL_METER: &str = "qaptar://level-meter";
pub const EVENT_TRANSCRIPTION_STATE: &str = "qaptar://transcription-state";
pub const EVENT_TRANSCRIPTION_PROGRESS: &str = "qaptar://transcription-progress";
pub const EVENT_TRANSCRIPTION_MODEL_DOWNLOAD: &str = "qaptar://transcription-model-download";
pub const EVENT_TRANSCRIPTION_LOG: &str = "qaptar://transcription-log";
pub const EVENT_TRANSCRIPTION_LOGS_SNAPSHOT: &str = "qaptar://transcription-logs-snapshot";
pub const EVENT_APP_QUIT_REQUESTED: &str = "qaptar://app-quit-requested";
pub const EVENT_TRANSCRIPTION_CHUNK: &str = "qaptar://transcription-chunk";

#[derive(Debug, Clone, serde::Serialize)]
pub struct TranscriptionChunkEvent {
    pub chunk_index: u32,
    pub status: String,
    pub text: String,
    pub error: Option<String>,
}

pub fn emit_log_entry<R: Runtime>(app: &AppHandle<R>, entry: LogEntry) {
    let _ = app.emit(EVENT_RECORDING_LOG, entry);
}

pub fn emit_recording_logs_snapshot<R: Runtime>(app: &AppHandle<R>, entries: Vec<LogEntry>) {
    let _ = app.emit(EVENT_RECORDING_LOGS_SNAPSHOT, entries);
}

pub fn emit_transcription_log_entry<R: Runtime>(app: &AppHandle<R>, entry: LogEntry) {
    let _ = app.emit(EVENT_TRANSCRIPTION_LOG, entry);
}

pub fn emit_transcription_logs_snapshot<R: Runtime>(app: &AppHandle<R>, entries: Vec<LogEntry>) {
    let _ = app.emit(EVENT_TRANSCRIPTION_LOGS_SNAPSHOT, entries);
}

pub fn emit_recording_state<R: Runtime>(app: &AppHandle<R>, state: RecordingState) {
    super::tray::update_tray_for_state(app, &state);
    let _ = app.emit(EVENT_RECORDING_STATE, state);
}

pub fn emit_level_meter<R: Runtime>(app: &AppHandle<R>, sample: LevelMeterSample) {
    let _ = app.emit(EVENT_LEVEL_METER, sample);
}

pub fn emit_transcription_state<R: Runtime>(app: &AppHandle<R>, state: TranscriptionState) {
    let _ = app.emit(EVENT_TRANSCRIPTION_STATE, state);
}

pub fn emit_transcription_progress<R: Runtime>(
    app: &AppHandle<R>,
    progress: TranscriptionProgress,
) {
    let _ = app.emit(EVENT_TRANSCRIPTION_PROGRESS, progress);
}

pub fn emit_transcription_model_download<R: Runtime>(
    app: &AppHandle<R>,
    progress: ModelDownloadProgress,
) {
    let _ = app.emit(EVENT_TRANSCRIPTION_MODEL_DOWNLOAD, progress);
}

pub fn emit_app_quit_requested<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.emit(EVENT_APP_QUIT_REQUESTED, ());
}

pub fn emit_transcription_chunk<R: Runtime>(app: &AppHandle<R>, event: TranscriptionChunkEvent) {
    let _ = app.emit(EVENT_TRANSCRIPTION_CHUNK, event);
}
