use std::sync::Arc;

use crate::recording::application::DEBUG_LOG;
use crate::recording::application::ports::StartupProbePort;
use crate::recording::domain::{CaptureMode, MicMode};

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
        let lines = self.ports.startup_probe.probe_startup_formats(
            mode,
            mic_mode_effective,
            render_device_id,
        );
        for line in &lines {
            DEBUG_LOG.event("info", "startup_probe", line, &[]);
        }
        lines
    }
}
