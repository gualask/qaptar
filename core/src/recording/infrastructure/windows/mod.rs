pub mod audio_sessions;
pub mod capture;
pub mod com;
pub mod diagnostics;
pub mod endpoints;
pub mod ports;
pub mod processes;

use std::sync::Arc;

use crate::recording::application::ports::PlatformRecordingPorts;

pub fn recording_ports() -> PlatformRecordingPorts {
    PlatformRecordingPorts {
        recorder: Arc::new(capture::recorder_port::WindowsRecorder),
        processes: Arc::new(ports::WindowsProcessesPort),
        process_loopback: Some(Arc::new(ports::WindowsProcessLoopbackPort)),
        render_devices: Arc::new(ports::WindowsRenderDevicesPort),
        startup_probe: Arc::new(ports::WindowsStartupProbePort),
    }
}
