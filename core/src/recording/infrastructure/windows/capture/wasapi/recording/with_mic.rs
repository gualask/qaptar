//! Render loopback + microphone recording path.

use super::RecordingRequest;

mod diagnostics;
mod gate_runtime;
mod meter;
mod mic_activity;
mod mic_chain;
mod recorder;
mod sync_controller;

pub(super) fn record_with_mic_to_wav(
    client: &windows::Win32::Media::Audio::IAudioClient,
    request: RecordingRequest<'_>,
    render_fmt: super::super::format::CaptureFormat,
) -> Result<(), String> {
    // Recorder owns the full runtime state and runs until stop is requested.
    recorder::Recorder::new(client, request, render_fmt)?.record(client)
}
