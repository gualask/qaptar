use crate::features::recording::dto::ProcessInfo;
use crate::features::recording::ports::processes::ProcessesPort;
use crate::infrastructure::error;
use crate::shared::error::AppResult;

pub struct WindowsProcessesPort;

impl ProcessesPort for WindowsProcessesPort {
    fn list_processes(&self) -> AppResult<Vec<ProcessInfo>> {
        let processes = error::run("list processes", || {
            error::str_result(crate::infrastructure::windows::processes::list_processes())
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
