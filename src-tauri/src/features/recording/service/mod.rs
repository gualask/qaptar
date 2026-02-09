use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::shared::error::AppResult;
use crate::shared::logging::AppLogStore;
use crate::shared::logging::{now_ms, push_bounded, MAX_UI_LOG_ENTRIES};

use super::ports::RecordingPorts;
use super::state::Inner;
use super::types::{LogEntry, LogLevel, RecordingState};

mod start;

pub struct RecordingService {
    ports: RecordingPorts,
    inner: Arc<Mutex<Inner>>,
    meter_enabled: Arc<AtomicBool>,
    render_gain_amp_bits: Arc<std::sync::atomic::AtomicU32>,
    mic_gain_amp_bits: Arc<std::sync::atomic::AtomicU32>,
}

impl RecordingService {
    pub fn new(ports: RecordingPorts) -> Self {
        Self {
            ports,
            inner: Arc::new(Mutex::new(Inner::default())),
            meter_enabled: Arc::new(AtomicBool::new(false)),
            render_gain_amp_bits: Arc::new(std::sync::atomic::AtomicU32::new(1.0f32.to_bits())),
            mic_gain_amp_bits: Arc::new(std::sync::atomic::AtomicU32::new(1.0f32.to_bits())),
        }
    }

    pub fn set_meter_enabled(&self, enabled: bool) {
        self.meter_enabled.store(enabled, Ordering::SeqCst);
    }

    pub fn set_gains_db(&self, render_gain_db: f32, mic_gain_db: f32) {
        self.render_gain_amp_bits.store(
            db_to_amp(render_gain_db).to_bits(),
            std::sync::atomic::Ordering::SeqCst,
        );
        self.mic_gain_amp_bits.store(
            db_to_amp(mic_gain_db).to_bits(),
            std::sync::atomic::Ordering::SeqCst,
        );
    }

    pub fn state(&self) -> RecordingState {
        self.inner.lock().unwrap().state.clone()
    }

    pub fn logs(&self) -> Vec<LogEntry> {
        self.inner.lock().unwrap().logs.clone()
    }

    pub fn clear_logs(&self) {
        self.inner.lock().unwrap().logs.clear();
    }

    pub fn append_log(
        &self,
        level: LogLevel,
        message: impl Into<String>,
        path: Option<String>,
    ) -> LogEntry {
        let message_string: String = message.into();
        let entry = LogEntry {
            ts_ms: now_ms(),
            level,
            message: message_string.clone(),
            path,
        };
        let mut inner = self.inner.lock().unwrap();
        push_bounded(&mut inner.logs, entry.clone(), MAX_UI_LOG_ENTRIES);
        entry
    }

    pub fn stop(&self) -> AppResult<()> {
        // Non-blocking stop: request stop and let the joiner thread finalize the WAV and emit state.
        let mut inner = self.inner.lock().unwrap();
        let Some(job) = inner.job.as_mut() else {
            return Ok(());
        };
        job.stop_requested_by_user.store(true, Ordering::SeqCst);
        job.stop.store(true, Ordering::SeqCst);
        Ok(())
    }

    pub fn reset(&self) -> AppResult<LogEntry> {
        let _ = self.stop();
        let mut inner = self.inner.lock().unwrap();
        inner.state = RecordingState::Idle;
        inner.logs.clear();

        let entry = LogEntry {
            ts_ms: now_ms(),
            level: LogLevel::Info,
            message: "Reset".to_string(),
            path: None,
        };
        push_bounded(&mut inner.logs, entry.clone(), MAX_UI_LOG_ENTRIES);
        Ok(entry)
    }
}

impl AppLogStore for RecordingService {
    fn append_log_entry(&self, level: LogLevel, message: String, path: Option<String>) -> LogEntry {
        self.append_log(level, message, path)
    }
}

fn db_to_amp(db: f32) -> f32 {
    if !db.is_finite() {
        return 1.0;
    }
    // Clamp to keep things sane and avoid extreme amplification.
    let db = db.clamp(-60.0, 24.0);
    10.0_f32.powf(db / 20.0)
}
