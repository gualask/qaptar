use crate::features::recording::ports::process_loopback::ProcessLoopbackPort;
use crate::shared::error::AppResult;

#[cfg(windows)]
use anyhow::Context;

#[cfg(not(windows))]
use crate::shared::error::AppError;

#[cfg(windows)]
use crate::infrastructure::error;

pub struct WindowsProcessLoopbackPort;

#[cfg(windows)]
impl ProcessLoopbackPort for WindowsProcessLoopbackPort {
    fn probe_activation(&self, pid: u32, timeout: std::time::Duration) -> AppResult<()> {
        error::run("process loopback activation", || {
            error::str_result(
                crate::infrastructure::windows::recording::activation::activate_process_loopback_audio_client_with_timeout(
                    pid, timeout,
                ),
            )
            .with_context(|| format!("activate_process_loopback_audio_client_with_timeout failed (pid={pid})"))?;
            Ok(())
        })
    }
}

#[cfg(not(windows))]
impl ProcessLoopbackPort for WindowsProcessLoopbackPort {
    fn probe_activation(&self, _pid: u32, _timeout: std::time::Duration) -> AppResult<()> {
        Err(AppError::unsupported_platform(
            "process loopback activation",
        ))
    }
}
