#[cfg(not(windows))]
pub fn find_active_pid_on_default_capture_endpoint(_pids: &[u32]) -> Result<Option<u32>, String> {
    Ok(None)
}

#[cfg(windows)]
pub fn find_active_pid_on_default_capture_endpoint(pids: &[u32]) -> Result<Option<u32>, String> {
    if pids.is_empty() {
        return Ok(None);
    }

    use windows::Win32::Media::Audio::{
        AudioSessionStateActive, IAudioSessionControl, IAudioSessionControl2,
        IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::core::Interface;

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
            return Ok(Some(pid));
        }
    }

    Ok(None)
}
