use crate::recording::application::ports::startup_probe::StartupProbePort;
use crate::recording::domain::MicMode;

pub struct WindowsStartupProbePort;

impl StartupProbePort for WindowsStartupProbePort {
    fn probe_startup_formats(
        &self,
        mic_mode: MicMode,
        render_device_id: Option<&str>,
    ) -> Vec<String> {
        crate::recording::infrastructure::windows::diagnostics::probe_startup_formats(
            mic_mode,
            render_device_id,
        )
    }
}
