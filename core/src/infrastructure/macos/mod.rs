pub mod recording;

use std::sync::Arc;

use crate::features::recording::ports::PlatformRecordingPorts;
use crate::infrastructure::dev::unsupported_ports::{
    UnsupportedAudioSessionsPort, UnsupportedProcessLoopbackPort, UnsupportedProcessesPort,
    UnsupportedRenderDevicesPort,
};

/// macOS captures only the system mix: the per-app ports are unsupported.
pub fn recording_ports() -> PlatformRecordingPorts {
    PlatformRecordingPorts {
        recorder: Arc::new(recording::recorder_port::MacRecorder),
        processes: Arc::new(UnsupportedProcessesPort),
        audio_sessions: Arc::new(UnsupportedAudioSessionsPort),
        process_loopback: Arc::new(UnsupportedProcessLoopbackPort),
        render_devices: Arc::new(UnsupportedRenderDevicesPort),
        startup_probe: Arc::new(recording::startup_probe::MacStartupProbePort),
    }
}
