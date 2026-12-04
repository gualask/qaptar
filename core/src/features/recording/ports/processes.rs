use crate::features::recording::dto::ProcessInfo;
use crate::shared::kernel::error::AppResult;

pub trait ProcessesPort: Send + Sync {
    fn list_processes(&self) -> AppResult<Vec<ProcessInfo>>;
}
