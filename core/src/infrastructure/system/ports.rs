use crate::features::transcription::domain::HardwareCapabilities;
use crate::features::transcription::ports::HardwareProbePort;

pub struct HostHardwareProbe;

impl HardwareProbePort for HostHardwareProbe {
    fn capabilities(&self) -> HardwareCapabilities {
        super::hardware_detect::detect()
    }
}
