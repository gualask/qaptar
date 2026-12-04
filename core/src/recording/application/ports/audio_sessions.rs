use crate::shared::kernel::error::AppResult;

pub trait AudioSessionsPort: Send + Sync {
    fn list_active_audio_session_pids(&self) -> AppResult<Vec<u32>>;

    fn best_session_peak_pid(
        &self,
        render_device_id: Option<&str>,
        candidate_pids: &[u32],
    ) -> AppResult<Option<(u32, f32)>>;
}
