use crate::recording::application::ports::processes::ProcessesPort;
use crate::recording::domain::ProcessInfo;
use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::AppResult;

pub struct WindowsProcessesPort;

impl ProcessesPort for WindowsProcessesPort {
    fn list_processes(&self) -> AppResult<Vec<ProcessInfo>> {
        let processes = anyhow_map::run("list processes", || {
            anyhow_map::str_result(
                crate::recording::infrastructure::windows::processes::list_processes(),
            )
        })?;
        Ok(processes
            .into_iter()
            .map(|p| ProcessInfo {
                pid: p.pid,
                parent_pid: p.parent_pid,
                name: p.name,
                exe_path: p.exe_path,
            })
            .collect())
    }
}
