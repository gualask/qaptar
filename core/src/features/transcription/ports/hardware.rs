use crate::features::transcription::domain::HardwareCapabilities;

pub trait HardwareProbePort: Send + Sync {
    fn capabilities(&self) -> HardwareCapabilities;
}
