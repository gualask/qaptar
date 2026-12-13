use anyhow::Context;

use crate::recording::application::ports::process_loopback::ProcessLoopbackPort;
use crate::recording::infrastructure::windows::capture::activation::activate_process_loopback_audio_client_with_timeout;
use crate::recording::infrastructure::windows::com::STUCK_CALL_TIMEOUT;
use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::AppResult;

pub struct WindowsProcessLoopbackPort;

impl ProcessLoopbackPort for WindowsProcessLoopbackPort {
    fn probe_activation(&self, pid: u32) -> AppResult<()> {
        anyhow_map::run("process loopback activation", || {
            anyhow_map::str_result(activate_process_loopback_audio_client_with_timeout(
                pid,
                STUCK_CALL_TIMEOUT,
            ))
            .with_context(|| format!("process loopback activation failed (pid={pid})"))?;
            Ok(())
        })
    }
}
