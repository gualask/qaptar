use anyhow::Context;

use crate::recording::application::ports::audio_sessions::AudioSessionsPort;
use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::AppResult;

pub struct WindowsAudioSessionsPort;

impl AudioSessionsPort for WindowsAudioSessionsPort {
    fn list_active_audio_session_pids(
        &self,
        render_device_id: Option<&str>,
    ) -> AppResult<Vec<u32>> {
        anyhow_map::run("list active audio sessions", || {
            anyhow_map::str_result(
                crate::recording::infrastructure::windows::audio_sessions::list_active_audio_session_pids(
                    render_device_id,
                ),
            )
            .context("list_active_audio_session_pids failed")
        })
    }

    fn best_session_peak_pid(
        &self,
        render_device_id: Option<&str>,
        candidate_pids: &[u32],
    ) -> AppResult<Option<(u32, f32)>> {
        anyhow_map::run("best session peak pid", || {
            anyhow_map::str_result(
                crate::recording::infrastructure::windows::audio_sessions::best_session_peak_pid(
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
