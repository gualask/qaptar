//! Windows WASAPI capture facade.
//!
//! This module exposes the minimal recording entry points used by higher
//! layers while keeping implementation details in submodules.

#[cfg(windows)]
mod capture_reader;
#[cfg(windows)]
mod format;
#[cfg(windows)]
mod recording;

#[cfg(windows)]
pub(crate) use format::{CaptureFormat, CaptureSampleFormat, parse_waveformatex_to_capture_format};

#[cfg(windows)]
/// Captures process/system loopback and optionally mixes microphone input.
pub use recording::record_shared_loopback_client_to_wav;

#[cfg(windows)]
pub(crate) use recording::{RecordingRequest, record_initialized_shared_client_to_wav};

#[cfg(windows)]
pub(crate) use recording::mix_format::{get_mix_format_ptr, initialize_shared_client};
