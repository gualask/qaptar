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
    use crate::recording::infrastructure::windows::capture::wasapi;
    use crate::recording::infrastructure::windows::endpoints::{
        audio_client, device_enumerator, resolve_render_device,
    };

    let _com = crate::recording::infrastructure::windows::com::ComMtaGuard::new()?;

    // The output device whose loopback is the source.
    let device = resolve_render_device(&device_enumerator()?, render_device_id)?;
    let client = audio_client(&device)?;

    wasapi::record_endpoint_loopback_to_wav(
        &client,
        wasapi::RecordingRequest {
            path,
            out_spec,
            mic_mode,
            mic_gate_pids: None,
            controls,
        },
    )
}
