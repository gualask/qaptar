use std::path::Path;

use crate::domain::{AudioSpec, MicMode, RecordingControls};

mod diagnostics;
mod gate_runtime;
mod meter;
mod mic_chain;
mod mic_input;
mod recorder;
mod sync_controller;

pub(super) fn record_with_mic_to_wav(
    client: &windows::Win32::Media::Audio::IAudioClient,
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    mic_gate_pids: Option<&[u32]>,
    controls: &RecordingControls,
    render_fmt: super::super::format::CaptureFormat,
) -> Result<(), String> {
    recorder::Recorder::new(
        client,
        path,
        out_spec,
        mic_mode,
        mic_gate_pids,
        controls,
        render_fmt,
    )?
    .record(client)
}
