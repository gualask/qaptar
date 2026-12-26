use crate::recording::domain::ProcessInfo;
use crate::shared::kernel::error::AppResult;

/// Keep the process list and the active output PIDs together. An adapter
/// that derives both from the same audio clients only needs to read them once.
#[derive(Default)]
pub struct ProcessAudioSnapshot {
    pub processes: Vec<ProcessInfo>,
    pub playing: Vec<u32>,
}

pub trait ProcessesPort: Send + Sync {
    fn audio_snapshot(&self, render_device_id: Option<&str>) -> AppResult<ProcessAudioSnapshot>;

    /// Adapters with a separate process table can skip audio enumeration.
    fn list_processes(&self) -> AppResult<Vec<ProcessInfo>> {
        Ok(self.audio_snapshot(None)?.processes)
    }
}
