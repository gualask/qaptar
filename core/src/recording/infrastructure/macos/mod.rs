mod audio_sessions;
mod capture;
mod capture_ring;
mod core_audio_tap;
mod microphone;
mod processes;
mod properties;
pub mod recorder_port;
pub mod startup_probe;

use std::sync::Arc;

use crate::recording::application::ports::PlatformRecordingPorts;
use crate::recording::infrastructure::unsupported::UnsupportedRenderDevicesPort;

pub fn recording_ports() -> PlatformRecordingPorts {
    PlatformRecordingPorts {
        recorder: Arc::new(recorder_port::MacRecorder),
        processes: Arc::new(audio_sessions::MacApps),
        process_loopback: None,
        render_devices: Arc::new(UnsupportedRenderDevicesPort),
        startup_probe: Arc::new(startup_probe::MacStartupProbePort),
    }
}
