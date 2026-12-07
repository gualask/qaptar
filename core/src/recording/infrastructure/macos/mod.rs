mod capture_ring;
mod core_audio_tap;
mod microphone;
pub mod recorder_port;
pub mod startup_probe;
mod system_mix;

use std::sync::Arc;

use crate::recording::application::ports::PlatformRecordingPorts;
use crate::recording::infrastructure::unsupported::{
    UnsupportedAudioSessionsPort, UnsupportedProcessLoopbackPort, UnsupportedProcessesPort,
    UnsupportedRenderDevicesPort,
};

/// macOS captures only the system mix: the per-app ports are unsupported.
pub fn recording_ports() -> PlatformRecordingPorts {
    PlatformRecordingPorts {
        recorder: Arc::new(recorder_port::MacRecorder),
        processes: Arc::new(UnsupportedProcessesPort),
        audio_sessions: Arc::new(UnsupportedAudioSessionsPort),
        process_loopback: Arc::new(UnsupportedProcessLoopbackPort),
        render_devices: Arc::new(UnsupportedRenderDevicesPort),
        startup_probe: Arc::new(startup_probe::MacStartupProbePort),
    }
}
