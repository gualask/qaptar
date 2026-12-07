use std::sync::Arc;

use crate::recording::application::ports::{AudioSessionsPort, ProcessesPort, RenderDevicesPort};
use crate::recording::domain::{AppEntry, ProcessInfo, RenderDeviceInfo, app_entries};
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

    /// The running apps, or only those playing audio now on the output
    /// device (`None`: the default one).
    pub fn list_apps(
        &self,
        playing_audio_only: bool,
        render_device_id: Option<&str>,
    ) -> AppResult<Vec<AppEntry>> {
        let mut processes = self.ports.processes.list_processes()?;
        if playing_audio_only {
            let playing = self
                .ports
                .audio_sessions
                .list_active_audio_session_pids(render_device_id)?;
            processes.retain(|process| playing.contains(&process.pid));
        }
        Ok(app_entries(&processes))
    }

    pub fn list_render_devices(&self) -> AppResult<Vec<RenderDeviceInfo>> {
        self.ports.render_devices.list_render_devices()
    }
}
