//! Windows WASAPI capture facade.
//!
//! This module exposes the minimal recording entry points used by higher
//! layers while keeping implementation details in submodules.

mod capture_reader;
mod format;
mod recording;

pub(crate) use format::{CaptureFormat, CaptureSampleFormat, MixFormat};

/// Captures process/system loopback and optionally mixes microphone input.
pub(crate) use recording::{
    RecordingRequest, record_endpoint_loopback_to_wav, record_process_loopback_to_wav,
};
