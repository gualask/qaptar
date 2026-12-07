use crate::shared::kernel::error::AppResult;

pub trait AudioSessionsPort: Send + Sync {
    /// The processes playing audio on the output device (`None`: the default one).
    fn list_active_audio_session_pids(&self, render_device_id: Option<&str>)
    -> AppResult<Vec<u32>>;

    fn best_session_peak_pid(
        &self,
        render_device_id: Option<&str>,
        candidate_pids: &[u32],
    ) -> AppResult<Option<(u32, f32)>>;
}
