use anyhow::Context;

use super::capture::AppCapture;
use crate::recording::application::ports::recorder::{
    RecordToWavRequest, RecorderPort, ResolvedCaptureTarget,
};
use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::AppResult;

pub struct MacRecorder;

impl RecorderPort for MacRecorder {
    fn supports_app_capture(&self) -> bool {
        true
    }

    fn supports_output_device_choice(&self) -> bool {
        false
    }

    fn record_to_wav(&self, req: RecordToWavRequest<'_>) -> AppResult<()> {
        let app = match &req.target {
            ResolvedCaptureTarget::SystemMix => None,
            ResolvedCaptureTarget::App { selection, pid } => {
                Some(AppCapture::new(*pid, selection, req.mic_mode)?)
            }
        };
        anyhow_map::run("record macOS audio", || {
            anyhow_map::str_result(super::capture::record_to_wav(&req, app)).with_context(|| {
                format!(
                    "Core Audio recording failed (path={}, target={:?}, mic_mode={:?})",
                    req.path.display(),
                    req.target,
                    req.mic_mode
                )
            })
        })
    }
}
