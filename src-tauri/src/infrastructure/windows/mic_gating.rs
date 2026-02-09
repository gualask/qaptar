#[cfg(not(windows))]
pub fn is_any_pid_active_on_default_capture_endpoint(_pids: &[u32]) -> Result<bool, String> {
    Ok(false)
}

#[cfg(windows)]
pub fn is_any_pid_active_on_default_capture_endpoint(pids: &[u32]) -> Result<bool, String> {
    if pids.is_empty() {
        return Ok(false);
    }

    use windows::core::Interface;
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, AudioSessionStateActive, IAudioSessionControl, IAudioSessionControl2,
        IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(|e| format!("CoCreateInstance(MMDeviceEnumerator) failed: {e:?}"))?;

    let device = unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) }
        .map_err(|e| format!("GetDefaultAudioEndpoint(eCapture) failed: {e:?}"))?;

    let manager: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_ALL, None) }
        .map_err(|e| format!("Activate(IAudioSessionManager2) failed: {e:?}"))?;

    let session_enum = unsafe { manager.GetSessionEnumerator() }
        .map_err(|e| format!("GetSessionEnumerator failed: {e:?}"))?;

    let count =
        unsafe { session_enum.GetCount() }.map_err(|e| format!("GetCount failed: {e:?}"))?;

    for i in 0..count {
        let session = match unsafe { session_enum.GetSession(i) } {
            Ok(s) => s,
            Err(_) => continue,
        };

        let control: IAudioSessionControl = session;
        let state = match unsafe { control.GetState() } {
            Ok(s) => s,
            Err(_) => continue,
        };
        if state != AudioSessionStateActive {
            continue;
        }

        let control2 = match control.cast::<IAudioSessionControl2>() {
            Ok(c2) => c2,
            Err(_) => continue,
        };

        let pid = match unsafe { control2.GetProcessId() } {
            Ok(p) => p,
            Err(_) => continue,
        };
        if pid == 0 {
            continue;
        }
        if pids.contains(&pid) {
            return Ok(true);
        }
    }

    Ok(false)
}
