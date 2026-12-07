//! Shared recording entry point for WASAPI loopback clients.

use std::path::Path;

use crate::recording::domain::{MicMode, RecordingControls};
use crate::shared::audio::{AudioSpec, SampleFormat};

mod client_init;
mod event_handle;
mod render_only;
mod with_mic;

#[derive(Clone, Copy)]
/// Immutable request payload used across recording backends.
pub struct RecordingRequest<'a> {
    /// Destination WAV path.
    pub path: &'a Path,
    /// The WAV's format.
    pub out_spec: AudioSpec,
    /// Microphone policy (`Off`, `On`, `Auto`/gated).
    pub mic_mode: MicMode,
    /// Optional PID filter used by mic auto-gate on per-app capture.
    pub mic_gate_pids: Option<&'a [u32]>,
    /// Shared runtime controls (stop flag, gains, meters).
    pub controls: &'a RecordingControls,
}

/// Records the loopback of a render endpoint, opened in its mix format.
pub fn record_endpoint_loopback_to_wav(
    client: &windows::Win32::Media::Audio::IAudioClient,
    request: RecordingRequest<'_>,
) -> Result<(), String> {
    let render_fmt = client_init::initialize_in_mix_format(client, true)?;
    record(client, request, render_fmt)
}

/// Records an activated process loopback `client`, opened in the WAV's rate
/// and channels as float, so the recorder only mixes and encodes.
pub fn record_process_loopback_to_wav(
    client: &windows::Win32::Media::Audio::IAudioClient,
    request: RecordingRequest<'_>,
) -> Result<(), String> {
    let spec = AudioSpec {
        sample_format: SampleFormat::Float32,
        ..request.out_spec
    };
    let render_fmt = client_init::initialize_process_loopback(client, spec)?;
    record(client, request, render_fmt)
}

/// Records the opened loopback `client`, mixing in the microphone unless it
/// is off.
fn record(
    client: &windows::Win32::Media::Audio::IAudioClient,
    request: RecordingRequest<'_>,
    render_fmt: super::format::CaptureFormat,
) -> Result<(), String> {
    if request.mic_mode == MicMode::Off {
        return render_only::record_render_only_to_wav(client, request, render_fmt);
    }

    with_mic::record_with_mic_to_wav(client, request, render_fmt)
}
