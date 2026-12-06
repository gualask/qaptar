//! Windows WASAPI capture facade.
//!
//! This module exposes the minimal recording entry points used by higher
//! layers while keeping implementation details in submodules.

mod capture_reader;
mod format;
mod recording;

pub(crate) use format::{CaptureFormat, CaptureSampleFormat, parse_waveformatex_to_capture_format};

/// Captures process/system loopback and optionally mixes microphone input.
pub use recording::record_shared_loopback_client_to_wav;

pub(crate) use recording::{RecordingRequest, record_initialized_shared_client_to_wav};

pub(crate) use recording::mix_format::{get_mix_format_ptr, initialize_shared_client};
