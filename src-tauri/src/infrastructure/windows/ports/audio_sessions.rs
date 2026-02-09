use anyhow::Context;

use crate::shared::error::AppResult;
use crate::features::recording::ports::audio_sessions::AudioSessionsPort;
use crate::infrastructure::error;

pub struct WindowsAudioSessionsPort;

impl AudioSessionsPort for WindowsAudioSessionsPort {
    fn list_active_audio_session_pids(&self) -> AppResult<Vec<u32>> {
        error::run("list active audio sessions", || {
            error::str_result(
                crate::infrastructure::windows::audio_sessions::list_active_audio_session_pids(),
            )
            .context("list_active_audio_session_pids failed")
        })
    }

    fn best_session_peak_pid(
        &self,
        render_device_id: Option<&str>,
        candidate_pids: &[u32],
    ) -> AppResult<Option<(u32, f32)>> {
        error::run("best session peak pid", || {
            error::str_result(
                crate::infrastructure::windows::audio_sessions::best_session_peak_pid(
                    render_device_id,
                    candidate_pids,
                ),
            )
            .with_context(|| {
                format!(
                    "best_session_peak_pid failed (render_device_id={:?}, candidates={})",
                    render_device_id,
                    candidate_pids.len()
                )
            })
        })
    }
}
