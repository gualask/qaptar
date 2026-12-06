use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread::JoinHandle;

use crate::shared::kernel::logging::LogEntry;

use crate::transcription::application::types::TranscriptionState;

#[derive(Debug)]
pub(super) struct TranscriptionJob {
    pub(super) id: u64,
    pub(super) stop: Arc<AtomicBool>,
    pub(super) stop_requested_by_user: Arc<AtomicBool>,
    pub(super) joiner: Option<JoinHandle<()>>,
}

#[derive(Debug, Default)]
pub(super) struct Inner {
    pub(super) state: TranscriptionState,
    pub(super) job: Option<TranscriptionJob>,
    pub(super) logs: Vec<LogEntry>,
    pub(super) next_job_id: u64,
}
