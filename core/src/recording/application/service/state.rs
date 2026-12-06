use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread::JoinHandle;

use crate::recording::application::types::{LogEntry, OnRecordingForceStopped};
use crate::recording::domain::RecordingState;

pub(super) struct RecordingJob {
    pub(super) id: u64,
    pub(super) path: String,
    pub(super) stop: Arc<AtomicBool>,
    pub(super) stop_requested_by_user: Arc<AtomicBool>,
    pub(super) joiner: Option<JoinHandle<()>>,
    pub(super) on_force_stopped: Option<OnRecordingForceStopped>,
}

#[derive(Default)]
pub(super) struct Inner {
    pub(super) state: RecordingState,
    pub(super) job: Option<RecordingJob>,
    pub(super) logs: Vec<LogEntry>,
    pub(super) next_job_id: u64,
}
