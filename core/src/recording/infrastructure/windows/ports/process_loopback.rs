use anyhow::Context;

use crate::recording::application::ports::process_loopback::ProcessLoopbackPort;
use crate::recording::infrastructure::windows::capture::activation::probe_process_loopback;
use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::AppResult;

pub struct WindowsProcessLoopbackPort;

impl ProcessLoopbackPort for WindowsProcessLoopbackPort {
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

    fn probe_activation(&self, pid: u32) -> AppResult<()> {
        anyhow_map::run("process loopback activation", || {
            anyhow_map::str_result(probe_process_loopback(pid))
                .with_context(|| format!("process loopback activation failed (pid={pid})"))
        })
    }
}
