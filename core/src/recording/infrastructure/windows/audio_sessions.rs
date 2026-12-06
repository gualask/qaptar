#[cfg(not(windows))]
pub fn list_active_audio_session_pids() -> Result<Vec<u32>, String> {
    Ok(Vec::new())
}

#[cfg(windows)]
pub fn list_active_audio_session_pids() -> Result<Vec<u32>, String> {
    let _com = crate::recording::infrastructure::windows::com::ComMtaGuard::new()?;

    unsafe { list_active_audio_session_pids_inner() }
}

#[cfg(not(windows))]
pub fn best_session_peak_pid(
    _render_device_id: Option<&str>,
    _candidate_pids: &[u32],
) -> Result<Option<(u32, f32)>, String> {
    Ok(None)
}

#[cfg(windows)]
pub fn best_session_peak_pid(
    render_device_id: Option<&str>,
    candidate_pids: &[u32],
) -> Result<Option<(u32, f32)>, String> {
    let _com = crate::recording::infrastructure::windows::com::ComMtaGuard::new()?;

    unsafe { best_session_peak_pid_inner(render_device_id, candidate_pids) }
}

#[cfg(windows)]
unsafe fn list_active_audio_session_pids_inner() -> Result<Vec<u32>, String> {
    unsafe {
        use std::collections::BTreeSet;

        use windows::Win32::Media::Audio::{
            AudioSessionStateActive, IAudioSessionControl, IAudioSessionControl2,
            IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
        };
        use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
        use windows::core::Interface;

        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("CoCreateInstance(MMDeviceEnumerator) failed: {e:?}"))?;

        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("GetDefaultAudioEndpoint failed: {e:?}"))?;

        let manager: IAudioSessionManager2 = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate(IAudioSessionManager2) failed: {e:?}"))?;

        let session_enum = manager
            .GetSessionEnumerator()
            .map_err(|e| format!("GetSessionEnumerator failed: {e:?}"))?;

        let count = session_enum
            .GetCount()
            .map_err(|e| format!("GetCount failed: {e:?}"))?;

        let mut pids = BTreeSet::<u32>::new();
        for i in 0..count {
            let session = match session_enum.GetSession(i) {
                Ok(s) => s,
                Err(_) => continue,
            };

            let control: IAudioSessionControl = session;
            let state = match control.GetState() {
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

            let pid = match control2.GetProcessId() {
                Ok(p) => p,
                Err(_) => continue,
            };
            if pid == 0 {
                continue;
            }
            pids.insert(pid);
        }

        Ok(pids.into_iter().collect())
    }
}

#[cfg(windows)]
unsafe fn best_session_peak_pid_inner(
    render_device_id: Option<&str>,
    candidate_pids: &[u32],
) -> Result<Option<(u32, f32)>, String> {
    unsafe {
        use std::collections::HashSet;

        use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
        use windows::Win32::Media::Audio::{
            IAudioSessionControl, IAudioSessionControl2, IAudioSessionManager2,
            IMMDeviceEnumerator, MMDeviceEnumerator,
        };
        use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
        use windows::core::Interface;

        let candidate_set: HashSet<u32> = candidate_pids.iter().copied().collect();
        if candidate_set.is_empty() {
            return Ok(None);
        }

        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("CoCreateInstance(MMDeviceEnumerator) failed: {e:?}"))?;

        let device =
            crate::recording::infrastructure::windows::render_devices::resolve_render_device(
                &enumerator,
                render_device_id,
            )?;

        let manager: IAudioSessionManager2 = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate(IAudioSessionManager2) failed: {e:?}"))?;

        let session_enum = manager
            .GetSessionEnumerator()
            .map_err(|e| format!("GetSessionEnumerator failed: {e:?}"))?;

        let count = session_enum
            .GetCount()
            .map_err(|e| format!("GetCount failed: {e:?}"))?;

        let mut best: Option<(u32, f32)> = None;
        for i in 0..count {
            let session = match session_enum.GetSession(i) {
                Ok(s) => s,
                Err(_) => continue,
            };

            let control: IAudioSessionControl = session;
            let control2 = match control.cast::<IAudioSessionControl2>() {
                Ok(c2) => c2,
                Err(_) => continue,
            };

            let pid = match control2.GetProcessId() {
                Ok(p) => p,
                Err(_) => continue,
            };
            if pid == 0 || !candidate_set.contains(&pid) {
                continue;
            }

            let meter = match control.cast::<IAudioMeterInformation>() {
                Ok(m) => m,
                Err(_) => continue,
            };

            let peak = match meter.GetPeakValue() {
                Ok(v) => v,
                Err(_) => continue,
            };

            match best {
                None => best = Some((pid, peak)),
                Some((_, best_peak)) if peak > best_peak => best = Some((pid, peak)),
                _ => {}
            }
        }

        Ok(best)
    }
}
