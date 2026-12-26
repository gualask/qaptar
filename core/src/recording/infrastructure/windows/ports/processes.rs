use crate::recording::application::ports::processes::{ProcessAudioSnapshot, ProcessesPort};
use crate::recording::domain::ProcessInfo;
use crate::recording::infrastructure::windows::audio_sessions::list_active_audio_session_pids;
use crate::recording::infrastructure::windows::processes::list_processes;
use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::AppResult;

pub struct WindowsProcessesPort;

impl ProcessesPort for WindowsProcessesPort {
    fn audio_snapshot(&self, render_device_id: Option<&str>) -> AppResult<ProcessAudioSnapshot> {
        let processes = self.list_processes()?;
        let playing = anyhow_map::run("list active audio sessions", || {
            anyhow_map::str_result(list_active_audio_session_pids(render_device_id))
        })?;
        Ok(ProcessAudioSnapshot { processes, playing })
    }

    fn list_processes(&self) -> AppResult<Vec<ProcessInfo>> {
        anyhow_map::run(
            "list processes",
            || anyhow_map::str_result(list_processes()),
        )
    }
}
