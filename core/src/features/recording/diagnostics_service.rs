use std::sync::Arc;

use crate::features::recording::domain::{CaptureMode, MicMode};
use crate::features::recording::ports::StartupProbePort;

pub struct DiagnosticsPorts {
    pub startup_probe: Arc<dyn StartupProbePort>,
}

pub struct DiagnosticsService {
    ports: DiagnosticsPorts,
}

impl DiagnosticsService {
    pub fn new(ports: DiagnosticsPorts) -> Self {
        Self { ports }
    }

    pub fn probe_startup_formats(
        &self,
        mode: &CaptureMode,
        mic_mode_effective: MicMode,
        render_device_id: Option<&str>,
    ) -> Vec<String> {
        self.ports
            .startup_probe
            .probe_startup_formats(mode, mic_mode_effective, render_device_id)
    }
}
