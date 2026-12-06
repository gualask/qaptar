pub fn probe_startup_formats(
    mode: &crate::recording::domain::CaptureMode,
    mic_mode_effective: crate::recording::domain::MicMode,
    render_device_id: Option<&str>,
) -> Vec<String> {
    use windows::Win32::Media::Audio::{
        IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

    let mut lines = Vec::<String>::new();

    let _guard = crate::recording::infrastructure::windows::com::ComMtaGuard::try_new();

    let enumerator: IMMDeviceEnumerator =
        match unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } {
            Ok(x) => x,
            Err(e) => {
                lines.push(format!(
                    "audio_probe: CoCreateInstance(MMDeviceEnumerator) failed: {e:?}"
                ));
                return lines;
            }
        };

    match crate::recording::infrastructure::windows::render_devices::resolve_render_device(
        &enumerator,
        render_device_id,
    ) {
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
        match unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) } {
            Ok(device) => {
                let client: Result<IAudioClient, _> = unsafe { device.Activate(CLSCTX_ALL, None) };
                match client {
                    Ok(client) => lines.extend(probe_client_mix_format("mic_mix_format", &client)),
                    Err(e) => lines.push(format!(
                        "mic_mix_format: error: Activate(IAudioClient) failed: {e:?}"
                    )),
                }
            }
            Err(e) => lines.push(format!(
                "mic_mix_format: error: GetDefaultAudioEndpoint(eCapture) failed: {e:?}"
            )),
        }
    }

    let _ = mode;

    lines
}

fn probe_client_mix_format(
    label: &str,
    client: &windows::Win32::Media::Audio::IAudioClient,
) -> Vec<String> {
    use windows::Win32::Media::Audio::WAVEFORMATEX;
    use windows::Win32::System::Com::CoTaskMemFree;

    struct CoTaskMemGuard(*mut WAVEFORMATEX);
    impl Drop for CoTaskMemGuard {
        fn drop(&mut self) {
            unsafe { CoTaskMemFree(Some(self.0.cast())) };
        }
    }

    let ptr: *mut WAVEFORMATEX = match unsafe { client.GetMixFormat() } {
        Ok(p) => p,
        Err(e) => return vec![format!("{label}: error: GetMixFormat failed: {e:?}")],
    };
    if ptr.is_null() {
        return vec![format!("{label}: error: GetMixFormat returned null")];
    }
    let _guard = CoTaskMemGuard(ptr);

    let fmt = unsafe {
        crate::recording::infrastructure::windows::capture::wasapi::parse_waveformatex_to_capture_format(ptr)
    };
    match fmt {
        Ok(f) => vec![format!(
            "{label}: {}",
            super::format::format_capture_format(f)
        )],
        Err(e) => vec![format!("{label}: error: {e}")],
    }
}
