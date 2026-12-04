//! Shared recording entry points for WASAPI loopback clients.

use std::path::Path;

use super::format::{parse_waveformatex_to_capture_format, CaptureFormat};
use crate::features::recording::domain::{MicMode, RecordingControls};
use crate::shared::audio::AudioSpec;

mod event_handle;
pub(crate) mod mix_format;
mod render_only;
mod with_mic;

#[derive(Clone, Copy)]
/// Immutable request payload used across recording backends.
pub struct RecordingRequest<'a> {
    /// Destination WAV path.
    pub path: &'a Path,
    /// Output file spec after optional DSP/downsampling.
    pub out_spec: AudioSpec,
    /// Microphone policy (`Off`, `On`, `Auto`/gated).
    pub mic_mode: MicMode,
    /// Optional PID filter used by mic auto-gate on per-app capture.
    pub mic_gate_pids: Option<&'a [u32]>,
    /// Shared runtime controls (stop flag, gains, meters).
    pub controls: &'a RecordingControls,
}

/// Records from an already initialized shared loopback client.
///
/// `render_fmt` must match the format used when initializing `client`.
pub fn record_initialized_shared_client_to_wav(
    client: &windows::Win32::Media::Audio::IAudioClient,
    request: RecordingRequest<'_>,
    render_fmt: CaptureFormat,
) -> Result<(), String> {
    if request.mic_mode == MicMode::Off {
        return render_only::record_render_only_to_wav(client, request, render_fmt);
    }

    with_mic::record_with_mic_to_wav(client, request, render_fmt)
}

/// Initializes loopback capture format and records to WAV.
///
/// This is the high-level entry point for shared-loopback clients.
pub fn record_shared_loopback_client_to_wav(
    client: &windows::Win32::Media::Audio::IAudioClient,
    request: RecordingRequest<'_>,
    render_loopback: bool,
) -> Result<(), String> {
    let use_event_callback = true;
    let render_mix =
        mix_format::get_and_prepare_mix_format(client, render_loopback, use_event_callback)?;
    let render_fmt = unsafe { parse_waveformatex_to_capture_format(render_mix.ptr)? };
    record_initialized_shared_client_to_wav(client, request, render_fmt)
}
