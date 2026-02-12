use std::path::Path;

use super::format::{parse_waveformatex_to_capture_format, CaptureFormat};
use crate::domain::{AudioSpec, MicMode, RecordingControls};

pub(crate) mod mix_format;
mod render_only;
mod with_mic;

pub fn record_initialized_shared_client_to_wav(
    client: &windows::Win32::Media::Audio::IAudioClient,
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    mic_gate_pids: Option<&[u32]>,
    controls: &RecordingControls,
    render_fmt: CaptureFormat,
) -> Result<(), String> {
    if mic_mode == MicMode::Off {
        return render_only::record_render_only_to_wav(
            client, path, out_spec, render_fmt, controls,
        );
    }

    with_mic::record_shared_loopback_client_to_wav_with_mic(
        client,
        path,
        out_spec,
        mic_mode,
        mic_gate_pids,
        controls,
        render_fmt,
    )
}

pub fn record_shared_loopback_client_to_wav(
    client: &windows::Win32::Media::Audio::IAudioClient,
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    mic_gate_pids: Option<&[u32]>,
    controls: &RecordingControls,
    render_loopback: bool,
) -> Result<(), String> {
    let use_event_callback = mic_mode != MicMode::Off;
    let render_mix =
        mix_format::get_and_prepare_mix_format(client, render_loopback, use_event_callback)?;
    let render_fmt = unsafe { parse_waveformatex_to_capture_format(render_mix.ptr)? };
    record_initialized_shared_client_to_wav(
        client,
        path,
        out_spec,
        mic_mode,
        mic_gate_pids,
        controls,
        render_fmt,
    )
}
