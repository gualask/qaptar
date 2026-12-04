pub mod audio_sessions;
pub mod com;
pub mod diagnostics;
pub mod mic_gating;
pub mod ports;
pub mod processes;
pub mod recording;
pub mod render_devices;

use std::sync::Arc;

use crate::features::recording::ports::PlatformRecordingPorts;

pub fn recording_ports() -> PlatformRecordingPorts {
    PlatformRecordingPorts {
        recorder: Arc::new(recording::recorder_port::WindowsRecorder),
        processes: Arc::new(ports::WindowsProcessesPort),
        audio_sessions: Arc::new(ports::WindowsAudioSessionsPort),
        process_loopback: Arc::new(ports::WindowsProcessLoopbackPort),
        render_devices: Arc::new(ports::WindowsRenderDevicesPort),
        startup_probe: Arc::new(ports::WindowsStartupProbePort),
    }
}
