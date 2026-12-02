use crate::shared::error::AppResult;

pub trait ProcessLoopbackPort: Send + Sync {
    fn probe_activation(&self, pid: u32, timeout: std::time::Duration) -> AppResult<()>;
}
