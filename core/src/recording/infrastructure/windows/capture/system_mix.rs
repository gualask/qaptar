use std::path::Path;

use crate::recording::domain::{MicMode, RecordingControls};
use crate::shared::audio::AudioSpec;

/// Records the default/selected render device mix (system mix).
pub fn record_system_mix_to_wav(
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    render_device_id: Option<&str>,
    controls: &RecordingControls,
) -> Result<(), String> {
    record_system_mix_to_wav_impl(path, out_spec, mic_mode, render_device_id, controls)
}

fn record_system_mix_to_wav_impl(
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    render_device_id: Option<&str>,
    controls: &RecordingControls,
) -> Result<(), String> {
    use crate::recording::infrastructure::windows::capture::wasapi;

    use windows::Win32::Media::Audio::{IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

    let _com = crate::recording::infrastructure::windows::com::ComMtaGuard::new()?;

    // Resolve the render endpoint that defines the loopback source.
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(|e| format!("CoCreateInstance(MMDeviceEnumerator) failed: {e:?}"))?;

    let device = crate::recording::infrastructure::windows::render_devices::resolve_render_device(
        &enumerator,
        render_device_id,
    )?;

    let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }
        .map_err(|e| format!("Activate(IAudioClient) failed: {e:?}"))?;

    // The recording layer handles optional mic mixing and output transcoding.
    wasapi::record_shared_loopback_client_to_wav(
        &client,
        wasapi::RecordingRequest {
            path,
            out_spec,
            mic_mode,
            mic_gate_pids: None,
            controls,
        },
        true,
    )
}
