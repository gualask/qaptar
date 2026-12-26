use crate::shared::kernel::error::AppResult;

/// Optional preflight for recorders that meter sessions and can test activation.
/// Without it, an active output stream is enough to start recording.
pub trait ProcessLoopbackPort: Send + Sync {
    fn best_session_peak_pid(
        &self,
        render_device_id: Option<&str>,
        candidate_pids: &[u32],
    ) -> AppResult<Option<(u32, f32)>>;

    /// Fails if the process cannot be captured or the system does not answer in time.
    fn probe_activation(&self, pid: u32) -> AppResult<()>;
}
