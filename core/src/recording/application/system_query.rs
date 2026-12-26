use std::sync::Arc;

use crate::recording::application::ports::{ProcessesPort, RenderDevicesPort};
use crate::recording::domain::{AppEntry, ProcessInfo, RenderDeviceInfo, app_entries};
use crate::shared::kernel::error::AppResult;

pub struct SystemQueryPorts {
    pub processes: Arc<dyn ProcessesPort>,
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
        let processes = if playing_audio_only {
            let mut snapshot = self.ports.processes.audio_snapshot(render_device_id)?;
            snapshot
                .processes
                .retain(|p| snapshot.playing.contains(&p.pid));
            snapshot.processes
        } else {
            self.list_processes()?
        };
        Ok(app_entries(&processes))
    }

    pub fn list_render_devices(&self) -> AppResult<Vec<RenderDeviceInfo>> {
        self.ports.render_devices.list_render_devices()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::application::ports::ProcessAudioSnapshot;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct System(AtomicUsize);

    impl ProcessesPort for System {
        fn audio_snapshot(&self, device: Option<&str>) -> AppResult<ProcessAudioSnapshot> {
            assert_eq!(device, Some("speakers"));
            self.0.fetch_add(1, Ordering::Relaxed);
            let processes = [10, 20].map(|pid| ProcessInfo {
                pid,
                parent_pid: 0,
                name: "Player".into(),
                exe_path: None,
            });
            Ok(ProcessAudioSnapshot {
                processes: processes.into(),
                playing: vec![20],
            })
        }
    }

    impl RenderDevicesPort for System {
        fn list_render_devices(&self) -> AppResult<Vec<RenderDeviceInfo>> {
            unreachable!()
        }
    }

    #[test]
    fn picker_filters_instances_before_grouping_from_one_audio_snapshot() {
        let system = Arc::new(System(AtomicUsize::new(0)));
        let query = SystemQueryService::new(SystemQueryPorts {
            processes: system.clone(),
            render_devices: system.clone(),
        });
        let apps = query.list_apps(true, Some("speakers")).unwrap();
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].pids, [20]);
        assert_eq!(system.0.load(Ordering::Relaxed), 1);
    }
}
