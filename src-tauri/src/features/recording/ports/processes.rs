use crate::shared::error::AppResult;
use crate::features::recording::dto::ProcessInfo;

pub trait ProcessesPort: Send + Sync {
    fn list_processes(&self) -> AppResult<Vec<ProcessInfo>>;
}
