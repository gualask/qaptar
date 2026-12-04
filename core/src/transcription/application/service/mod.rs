mod state;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::shared::kernel::logging::{
    now_ms, push_bounded, AppLogStore, LogEntry, LogLevel, MAX_UI_LOG_ENTRIES,
};
use crate::transcription::application::ports::TranscriptionPorts;
use crate::transcription::application::service::state::Inner;
use crate::transcription::application::types::{TranscriptionProgress, TranscriptionState};

mod job_runner;
mod start;

pub struct TranscriptionService {
    ports: TranscriptionPorts,
    inner: Arc<Mutex<Inner>>,
}

impl TranscriptionService {
    pub fn new(ports: TranscriptionPorts) -> Self {
        Self {
            ports,
            inner: Arc::new(Mutex::new(Inner::default())),
        }
    }

    pub fn state(&self) -> TranscriptionState {
        self.inner.lock().unwrap().state.clone()
    }

    pub fn logs(&self) -> Vec<LogEntry> {
        self.inner.lock().unwrap().logs.clone()
    }

    pub fn clear_logs(&self) {
        self.inner.lock().unwrap().logs.clear();
    }

    pub fn cancel(&self) -> AppResult<()> {
        let mut inner = self.inner.lock().unwrap();
        let Some(job) = inner.job.as_mut() else {
            return Ok(());
        };
        job.stop_requested_by_user.store(true, Ordering::SeqCst);
        job.stop.store(true, Ordering::SeqCst);

        if let TranscriptionState::Running {
            wav_path,
            progress,
            cancel_requested: _,
        } = inner.state.clone()
        {
            inner.state = TranscriptionState::Running {
                wav_path,
                progress,
                cancel_requested: true,
            };
        }
        Ok(())
    }

    pub fn ports(&self) -> &TranscriptionPorts {
        &self.ports
    }

    pub fn release_resources(&self) -> AppResult<()> {
        self.ports.engine.clear_model_cache();
        Ok(())
    }

    pub(crate) fn initial_progress(total_chunks: u32) -> TranscriptionProgress {
        let total_chunks = total_chunks.max(1);
        TranscriptionProgress {
            done_chunks: 0,
            total_chunks,
            percent: 0,
        }
    }

    pub(crate) fn progress_for(done_chunks: u32, total_chunks: u32) -> TranscriptionProgress {
        let total_chunks = total_chunks.max(1);
        let done_chunks = done_chunks.min(total_chunks);
        let percent = ((done_chunks as f32 / total_chunks as f32) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8;
        TranscriptionProgress {
            done_chunks,
            total_chunks,
            percent,
        }
    }

    /// Whether a job is running or finishing.
    pub fn is_busy(&self) -> bool {
        self.inner.lock().unwrap().job.is_some()
    }

    /// Whether the user asked the running job to stop and it has not yet.
    pub fn is_cancelling(&self) -> bool {
        let inner = self.inner.lock().unwrap();
        inner.job.is_some()
            && matches!(
                inner.state,
                TranscriptionState::Running {
                    cancel_requested: true,
                    ..
                }
            )
    }

    pub(crate) fn ensure_no_job(&self) -> AppResult<()> {
        if self.is_busy() {
            return Err(AppError::busy("already transcribing"));
        }
        Ok(())
    }

    pub(crate) fn ensure_idle(&self) -> AppResult<u64> {
        let mut inner = self.inner.lock().unwrap();
        if inner.job.is_some() {
            return Err(AppError::busy("already transcribing"));
        }
        let job_id = inner.next_job_id;
        inner.next_job_id = inner.next_job_id.wrapping_add(1);
        Ok(job_id)
    }
}

impl AppLogStore for TranscriptionService {
    fn append_log_entry(&self, level: LogLevel, message: String, path: Option<String>) -> LogEntry {
        let entry = LogEntry {
            ts_ms: now_ms(),
            level,
            message,
            path,
        };
        let mut inner = self.inner.lock().unwrap();
        push_bounded(&mut inner.logs, entry.clone(), MAX_UI_LOG_ENTRIES);
        entry
    }
}
