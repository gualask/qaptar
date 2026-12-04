use anyhow::Context;

use crate::recording::application::ports::recorder::{RecordToWavRequest, RecorderPort};
use crate::recording::domain::CaptureMode;
use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::{AppError, AppResult};

pub struct MacRecorder;

impl RecorderPort for MacRecorder {
    fn supports_app_capture(&self) -> bool {
        false
    }

    fn supports_output_device_choice(&self) -> bool {
        false
    }

    fn record_to_wav(&self, req: RecordToWavRequest<'_>) -> AppResult<()> {
        let out_spec = req.profile.spec();

        match req.mode {
            CaptureMode::SystemMix => anyhow_map::run("record macOS system mix", || {
                anyhow_map::str_result(super::system_mix::record_system_mix_to_wav(
                    req.path,
                    out_spec,
                    req.mic_mode,
                    req.render_device_id,
                    req.controls,
                ))
                .with_context(|| {
                    format!(
                        "record_system_mix_to_wav failed (path={}, mic_mode={:?}, render_device_id={:?})",
                        req.path.display(),
                        req.mic_mode,
                        req.render_device_id
                    )
                })
            }),
            CaptureMode::App { .. } => {
                Err(AppError::unsupported_platform("macOS per-app recording"))
            }
        }
    }
}
