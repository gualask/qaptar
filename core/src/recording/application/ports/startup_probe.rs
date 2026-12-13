use crate::recording::domain::MicMode;

pub trait StartupProbePort: Send + Sync {
    /// The formats of the devices a recording opens, or why they cannot be
    /// read: one line each, in English, for the diagnostic log.
    fn probe_startup_formats(
        &self,
        mic_mode: MicMode,
        render_device_id: Option<&str>,
    ) -> Vec<String>;
}
