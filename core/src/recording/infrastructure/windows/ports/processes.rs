use crate::recording::application::ports::processes::ProcessesPort;
use crate::recording::domain::ProcessInfo;
use crate::recording::infrastructure::windows::processes::list_processes;
use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::AppResult;

pub struct WindowsProcessesPort;

impl ProcessesPort for WindowsProcessesPort {
    fn list_processes(&self) -> AppResult<Vec<ProcessInfo>> {
        anyhow_map::run(
            "list processes",
            || anyhow_map::str_result(list_processes()),
        )
    }
}
