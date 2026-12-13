use crate::shared::kernel::error::AppResult;

pub trait ProcessLoopbackPort: Send + Sync {
    /// Fails when the process cannot be captured, or the system does not
    /// answer in time.
    fn probe_activation(&self, pid: u32) -> AppResult<()>;
}
