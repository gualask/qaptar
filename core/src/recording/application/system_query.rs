use std::sync::Arc;

use crate::recording::application::ports::{AudioSessionsPort, ProcessesPort, RenderDevicesPort};
use crate::recording::domain::{app_entries, AppEntry, ProcessInfo, RenderDeviceInfo};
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

    /// The running apps, or only those playing audio now.
    pub fn list_apps(&self, playing_audio_only: bool) -> AppResult<Vec<AppEntry>> {
        let mut processes = self.ports.processes.list_processes()?;
        if playing_audio_only {
            let playing = self.ports.audio_sessions.list_active_audio_session_pids()?;
            processes.retain(|process| playing.contains(&process.pid));
        }
        Ok(app_entries(&processes))
    }

    pub fn list_render_devices(&self) -> AppResult<Vec<RenderDeviceInfo>> {
        self.ports.render_devices.list_render_devices()
    }
}
