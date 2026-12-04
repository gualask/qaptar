mod state;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::shared::kernel::error::AppResult;
use crate::shared::kernel::logging::AppLogStore;
use crate::shared::kernel::logging::{now_ms, push_bounded, MAX_UI_LOG_ENTRIES};

use crate::recording::application::ports::RecordingPorts;
use crate::recording::application::types::{LogEntry, LogLevel};
use crate::recording::domain::RecordingState;
use state::Inner;

mod start;

pub struct ForceStopOutcome {
    pub state: RecordingState,
    pub warning: Option<String>,
}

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
        let Some(job) = inner.job.as_ref() else {
            return Ok(());
        };
        job.stop_requested_by_user.store(true, Ordering::SeqCst);
        job.stop.store(true, Ordering::SeqCst);

        inner.state = RecordingState::Stopping {
            path: job.path.clone(),
            requested_at_ms: now_ms(),
        };
        Ok(())
    }

    pub fn active_stopping_job_id(&self) -> Option<u64> {
        let inner = self.inner.lock().unwrap();
        match (&inner.job, &inner.state) {
            (Some(job), RecordingState::Stopping { .. }) => Some(job.id),
            _ => None,
        }
    }

    pub fn force_stop(&self) -> AppResult<ForceStopOutcome> {
        let mut inner = self.inner.lock().unwrap();
        let Some(job) = inner.job.take() else {
            inner.state = RecordingState::Idle;
            return Ok(ForceStopOutcome {
                state: inner.state.clone(),
                warning: None,
            });
        };

        job.stop_requested_by_user.store(true, Ordering::SeqCst);
        job.stop.store(true, Ordering::SeqCst);

        let warning = force_stop_warning(&job.path);
        inner.state = RecordingState::Error {
            message: "Recording force-stopped.".to_string(),
        };
        Ok(ForceStopOutcome {
            state: inner.state.clone(),
            warning: Some(warning),
        })
    }

    pub fn force_stop_if_still_stopping(&self, job_id: u64) -> AppResult<Option<ForceStopOutcome>> {
        let mut inner = self.inner.lock().unwrap();
        let should_force = matches!(
            (&inner.job, &inner.state),
            (Some(job), RecordingState::Stopping { .. }) if job.id == job_id
        );

        if !should_force {
            return Ok(None);
        }

        let Some(job) = inner.job.take() else {
            return Ok(None);
        };
        job.stop_requested_by_user.store(true, Ordering::SeqCst);
        job.stop.store(true, Ordering::SeqCst);

        let warning = force_stop_warning(&job.path);
        inner.state = RecordingState::Error {
            message: "Recording force-stopped after stop timeout.".to_string(),
        };
        Ok(Some(ForceStopOutcome {
            state: inner.state.clone(),
            warning: Some(warning),
        }))
    }

    pub fn reset(&self) -> AppResult<LogEntry> {
        let _ = self.force_stop();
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

fn force_stop_warning(path: &str) -> String {
    format!(
        "The partial WAV may need repair, and qaptar should be restarted to release any stuck audio resources: {path}"
    )
}
