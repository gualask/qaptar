#[cfg(windows)]
mod capture_reader;
#[cfg(windows)]
mod format;
#[cfg(windows)]
mod recording;

#[cfg(windows)]
pub(crate) use format::{parse_waveformatex_to_capture_format, CaptureFormat, CaptureSampleFormat};

#[cfg(windows)]
pub use recording::record_shared_loopback_client_to_wav;

#[cfg(windows)]
pub(crate) use recording::record_initialized_shared_client_to_wav;

#[cfg(windows)]
pub(crate) use recording::mix_format::{get_mix_format_ptr, initialize_shared_client};
