#[cfg(not(windows))]
pub fn probe_startup_formats(
    _mode: &crate::features::recording::domain::CaptureMode,
    _mic_mode_effective: crate::features::recording::domain::MicMode,
    _render_device_id: Option<&str>,
) -> Vec<String> {
    Vec::new()
}

#[cfg(windows)]
mod format;
#[cfg(windows)]
mod probe;

#[cfg(windows)]
pub use probe::probe_startup_formats;
