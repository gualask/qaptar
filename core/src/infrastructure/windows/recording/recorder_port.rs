use anyhow::Context;

use crate::domain::CaptureMode;
use crate::features::recording::ports::recorder::{RecordToWavRequest, RecorderPort};
use crate::infrastructure::error;
use crate::shared::error::{AppError, AppResult};

pub struct WindowsRecorder;

impl RecorderPort for WindowsRecorder {
    fn supports_app_capture(&self) -> bool {
        true
    }

    fn record_to_wav(&self, req: RecordToWavRequest<'_>) -> AppResult<()> {
        let out_spec = req.profile.spec();

        match req.mode {
            CaptureMode::SystemMix => error::run("record system mix", || {
                error::str_result(
                    crate::infrastructure::windows::recording::system_mix::record_system_mix_to_wav(
                        req.path,
                        out_spec,
                        req.mic_mode,
                        req.render_device_id,
                        req.controls,
                    ),
                )
                .with_context(|| {
                    format!(
                        "record_system_mix_to_wav failed (path={}, mic_mode={:?}, render_device_id={:?})",
                        req.path.display(),
                        req.mic_mode,
                        req.render_device_id
                    )
                })
            }),
            CaptureMode::App { selected_app } => {
                let _selection = selected_app.ok_or_else(|| {
                    AppError::invalid_input("app capture requires a selected app")
                })?;
                let pid = req.resolved_app_pid.ok_or_else(|| {
                    AppError::invalid_input("app capture requires a resolved pid")
                })?;

                error::run("record process loopback", || {
                    error::str_result(
                        crate::infrastructure::windows::recording::per_app::record_process_loopback_to_wav(
                            pid,
                            req.path,
                            out_spec,
                            req.mic_mode,
                            req.render_device_id,
                            req.controls,
                        ),
                    )
                    .with_context(|| {
                        format!(
                            "record_process_loopback_to_wav failed (pid={pid}, path={}, mic_mode={:?}, render_device_id={:?})",
                            req.path.display(),
                            req.mic_mode,
                            req.render_device_id
                        )
                    })
                })
            }
        }
    }
}
