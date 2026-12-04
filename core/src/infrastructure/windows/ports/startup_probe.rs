use crate::features::recording::ports::startup_probe::StartupProbePort;

pub struct WindowsStartupProbePort;

impl StartupProbePort for WindowsStartupProbePort {
    fn probe_startup_formats(
        &self,
        mode: &crate::features::recording::domain::CaptureMode,
        mic_mode_effective: crate::features::recording::domain::MicMode,
        render_device_id: Option<&str>,
    ) -> Vec<String> {
        crate::infrastructure::windows::diagnostics::probe_startup_formats(
            mode,
            mic_mode_effective,
            render_device_id,
        )
    }
}
