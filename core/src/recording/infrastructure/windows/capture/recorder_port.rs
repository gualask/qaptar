use anyhow::Context;

use crate::recording::application::ports::recorder::{
    RecordToWavRequest, RecorderPort, ResolvedCaptureTarget,
};
use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::AppResult;

pub struct WindowsRecorder;

impl RecorderPort for WindowsRecorder {
    fn supports_app_capture(&self) -> bool {
        true
    }

    fn supports_output_device_choice(&self) -> bool {
        true
    }

    fn record_to_wav(&self, req: RecordToWavRequest<'_>) -> AppResult<()> {
        let out_spec = req.profile.spec();

        match req.target {
            ResolvedCaptureTarget::SystemMix => anyhow_map::run("record system mix", || {
                anyhow_map::str_result(
                    super::system_mix::record_system_mix_to_wav(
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
            ResolvedCaptureTarget::App { pid, .. } => {
                anyhow_map::run("record process loopback", || {
                    anyhow_map::str_result(
                        super::per_app::record_process_loopback_to_wav(
                            pid,
                            req.path,
                            out_spec,
                            req.mic_mode,
                            req.controls,
                        ),
                    )
                    .with_context(|| {
                        format!(
                            "record_process_loopback_to_wav failed (pid={pid}, path={}, mic_mode={:?})",
                            req.path.display(),
                            req.mic_mode
                        )
                    })
                })
            }
        }
    }
}
