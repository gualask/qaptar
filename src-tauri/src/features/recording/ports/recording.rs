use std::sync::Arc;

use super::{AudioSessionsPort, ProcessLoopbackPort, ProcessesPort, RecorderPort};

pub struct RecordingPorts {
    pub recorder: Arc<dyn RecorderPort>,
    pub processes: Arc<dyn ProcessesPort>,
    pub audio_sessions: Arc<dyn AudioSessionsPort>,
    pub process_loopback: Arc<dyn ProcessLoopbackPort>,
}

