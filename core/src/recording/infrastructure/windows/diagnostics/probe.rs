pub fn probe_startup_formats(
    mode: &crate::recording::domain::CaptureMode,
    mic_mode_effective: crate::recording::domain::MicMode,
    render_device_id: Option<&str>,
) -> Vec<String> {
    use windows::Win32::Media::Audio::IAudioClient;
    use windows::Win32::System::Com::CLSCTX_ALL;

    use crate::recording::infrastructure::windows::endpoints::{
        default_microphone, device_enumerator, resolve_render_device,
    };

    let mut lines = Vec::<String>::new();

    let _guard = crate::recording::infrastructure::windows::com::ComMtaGuard::try_new();

    let enumerator = match device_enumerator() {
        Ok(enumerator) => enumerator,
        Err(e) => {
            lines.push(format!("audio_probe: {e}"));
            return lines;
        }
    };

    match resolve_render_device(&enumerator, render_device_id) {
        Ok(device) => {
            let client: Result<IAudioClient, _> = unsafe { device.Activate(CLSCTX_ALL, None) };
            match client {
                Ok(client) => lines.extend(probe_client_mix_format("render_mix_format", &client)),
                Err(e) => lines.push(format!(
                    "render_mix_format: error: Activate(IAudioClient) failed: {e:?}"
                )),
            }
        }
        Err(e) => lines.push(format!("render_mix_format: error: {e}")),
    }

    if mic_mode_effective != crate::recording::domain::MicMode::Off {
        match default_microphone(&enumerator) {
            Ok(device) => {
                let client: Result<IAudioClient, _> = unsafe { device.Activate(CLSCTX_ALL, None) };
                match client {
                    Ok(client) => lines.extend(probe_client_mix_format("mic_mix_format", &client)),
                    Err(e) => lines.push(format!(
                        "mic_mix_format: error: Activate(IAudioClient) failed: {e:?}"
                    )),
                }
            }
            Err(e) => lines.push(format!("mic_mix_format: error: {e}")),
        }
    }

    let _ = mode;

    lines
}

fn probe_client_mix_format(
    label: &str,
    client: &windows::Win32::Media::Audio::IAudioClient,
) -> Vec<String> {
    let format = crate::recording::infrastructure::windows::capture::wasapi::MixFormat::of(client)
        .and_then(|mix| mix.capture_format());
    match format {
        Ok(f) => vec![format!(
            "{label}: {}",
            super::format::format_capture_format(f)
        )],
        Err(e) => vec![format!("{label}: error: {e}")],
    }
}
