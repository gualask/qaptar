use std::sync::Arc;

use super::{
    AudioSessionsPort, ProcessLoopbackPort, ProcessesPort, RecorderPort, RecordingOutputPort,
    RenderDevicesPort, StartupProbePort,
};

#[derive(Clone)]
pub struct RecordingPorts {
    pub recorder: Arc<dyn RecorderPort>,
    pub processes: Arc<dyn ProcessesPort>,
    pub audio_sessions: Arc<dyn AudioSessionsPort>,
    pub process_loopback: Arc<dyn ProcessLoopbackPort>,
    pub output: Arc<dyn RecordingOutputPort>,
    pub startup_probe: Arc<dyn StartupProbePort>,
}

/// The recording adapters of one platform, chosen once by the wiring.
pub struct PlatformRecordingPorts {
    pub recorder: Arc<dyn RecorderPort>,
    pub processes: Arc<dyn ProcessesPort>,
    pub audio_sessions: Arc<dyn AudioSessionsPort>,
    pub process_loopback: Arc<dyn ProcessLoopbackPort>,
    pub render_devices: Arc<dyn RenderDevicesPort>,
    pub startup_probe: Arc<dyn StartupProbePort>,
}
