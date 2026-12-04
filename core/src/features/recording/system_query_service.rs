use std::sync::Arc;

use crate::features::recording::dto::{ProcessInfo, RenderDeviceInfo};
use crate::features::recording::ports::{AudioSessionsPort, ProcessesPort, RenderDevicesPort};
use crate::shared::kernel::error::AppResult;

pub struct SystemQueryPorts {
    pub processes: Arc<dyn ProcessesPort>,
    pub audio_sessions: Arc<dyn AudioSessionsPort>,
    pub render_devices: Arc<dyn RenderDevicesPort>,
}

pub struct SystemQueryService {
    ports: SystemQueryPorts,
}

impl SystemQueryService {
    pub fn new(ports: SystemQueryPorts) -> Self {
        Self { ports }
    }

    pub fn list_processes(&self) -> AppResult<Vec<ProcessInfo>> {
        self.ports.processes.list_processes()
    }

    pub fn list_active_audio_session_pids(&self) -> AppResult<Vec<u32>> {
        self.ports.audio_sessions.list_active_audio_session_pids()
    }

    pub fn list_render_devices(&self) -> AppResult<Vec<RenderDeviceInfo>> {
        self.ports.render_devices.list_render_devices()
    }
}
