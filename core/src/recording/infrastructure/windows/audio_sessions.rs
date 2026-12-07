use windows::Win32::Media::Audio::{
    AudioSessionStateActive, IAudioSessionControl, IAudioSessionControl2, IAudioSessionManager2,
    IMMDevice,
};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::Interface;

use crate::recording::infrastructure::windows::endpoints::{
    default_microphone, device_enumerator, resolve_render_device,
};

/// An audio session of a process on an endpoint.
pub(crate) struct Session {
    pub(crate) pid: u32,
    pub(crate) control: IAudioSessionControl,
}

impl Session {
    pub(crate) fn is_active(&self) -> bool {
        unsafe { self.control.GetState() }.is_ok_and(|state| state == AudioSessionStateActive)
    }
}

/// The sessions on `device` that belong to a process; a session that cannot
/// be read is skipped.
pub(crate) fn sessions(device: &IMMDevice) -> Result<Vec<Session>, String> {
    let manager: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_ALL, None) }
        .map_err(|e| format!("Activate(IAudioSessionManager2) failed: {e:?}"))?;
    let session_enum = unsafe { manager.GetSessionEnumerator() }
        .map_err(|e| format!("GetSessionEnumerator failed: {e:?}"))?;
    let count =
        unsafe { session_enum.GetCount() }.map_err(|e| format!("GetCount failed: {e:?}"))?;

    Ok((0..count)
        .filter_map(|i| {
            let control = unsafe { session_enum.GetSession(i) }.ok()?;
            let pid = unsafe { control.cast::<IAudioSessionControl2>().ok()?.GetProcessId() }
                .ok()
                .filter(|&pid| pid != 0)?;
            Some(Session { pid, control })
        })
        .collect())
}

/// The processes playing audio on the output device.
pub fn list_active_audio_session_pids(render_device_id: Option<&str>) -> Result<Vec<u32>, String> {
    let _com = crate::recording::infrastructure::windows::com::ComMtaGuard::new()?;
    let device = resolve_render_device(&device_enumerator()?, render_device_id)?;

    let mut pids: Vec<u32> = sessions(&device)?
        .into_iter()
        .filter(Session::is_active)
        .map(|session| session.pid)
        .collect();
    pids.sort_unstable();
    pids.dedup();
    Ok(pids)
}

/// The candidate whose session on the output device peaks highest, with its peak.
pub fn best_session_peak_pid(
    render_device_id: Option<&str>,
    candidate_pids: &[u32],
) -> Result<Option<(u32, f32)>, String> {
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;

    if candidate_pids.is_empty() {
        return Ok(None);
    }
    let _com = crate::recording::infrastructure::windows::com::ComMtaGuard::new()?;
    let device = resolve_render_device(&device_enumerator()?, render_device_id)?;

    let mut best: Option<(u32, f32)> = None;
    for session in sessions(&device)? {
        if !candidate_pids.contains(&session.pid) {
            continue;
        }
        let Ok(meter) = session.control.cast::<IAudioMeterInformation>() else {
            continue;
        };
        let Ok(peak) = (unsafe { meter.GetPeakValue() }) else {
            continue;
        };
        if best.is_none_or(|(_, best_peak)| peak > best_peak) {
            best = Some((session.pid, peak));
        }
    }
    Ok(best)
}

/// The first of `pids` with an active session on the default microphone.
pub fn find_active_pid_on_default_capture_endpoint(pids: &[u32]) -> Result<Option<u32>, String> {
    if pids.is_empty() {
        return Ok(None);
    }
    let device = default_microphone(&device_enumerator()?)?;

    Ok(sessions(&device)?
        .into_iter()
        .find(|session| session.is_active() && pids.contains(&session.pid))
        .map(|session| session.pid))
}
