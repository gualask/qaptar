use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::recording::application::DEBUG_LOG;
use crate::recording::application::types::{LogEntry, OnRecordingForceStopped};
use crate::recording::domain::RecordingState;
use crate::shared::kernel::error::{AppError, AppResult};

pub(super) struct RecordingJob {
    pub(super) id: u64,
    /// The WAV, once the folder is ready.
    pub(super) path: Option<String>,
    pub(super) stop: Arc<AtomicBool>,
    pub(super) on_force_stopped: Option<OnRecordingForceStopped>,
}

impl RecordingJob {
    /// Ends the log session of a job taken by `Inner::abandon_job`.
    pub(super) fn end_abandoned_session(&self, msg: &str) {
        if let Some(path) = &self.path {
            DEBUG_LOG.end_session_for_wav(path, "warn", msg, &[("partial_wav", path)]);
        }
    }
}

#[derive(Default)]
pub(super) struct Inner {
    pub(super) state: RecordingState,
    pub(super) job: Option<RecordingJob>,
    pub(super) logs: Vec<LogEntry>,
    next_job_id: u64,
}

impl Inner {
    /// Registers the service's one job and returns its id.
    pub(super) fn open_job(
        &mut self,
        stop: Arc<AtomicBool>,
        on_force_stopped: Option<OnRecordingForceStopped>,
    ) -> AppResult<u64> {
        if self.job.is_some() {
            return Err(AppError::busy("already recording"));
        }
        let id = self.next_job_id;
        self.next_job_id = id.wrapping_add(1);
        self.state = RecordingState::Preparing;
        self.job = Some(RecordingJob {
            id,
            path: None,
            stop,
            on_force_stopped,
        });
        Ok(id)
    }

    /// The job `id`, unless it was stopped or abandoned.
    pub(super) fn running_job(&mut self, id: u64) -> Option<&mut RecordingJob> {
        self.job
            .as_mut()
            .filter(|job| job.id == id && !job.stop.load(Ordering::SeqCst))
    }

    /// Takes the job away from its threads, which may be stuck in an audio
    /// device: what they still report is ignored. The caller sets the state.
    pub(super) fn abandon_job(&mut self) -> Option<RecordingJob> {
        let job = self.job.take()?;
        job.stop.store(true, Ordering::SeqCst);
        Some(job)
    }
}
