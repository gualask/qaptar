use crate::features::recording::domain::{CaptureMode, MicMode};

pub trait StartupProbePort: Send + Sync {
    fn probe_startup_formats(
        &self,
        mode: &CaptureMode,
        mic_mode_effective: MicMode,
        render_device_id: Option<&str>,
    ) -> Vec<String>;
}
