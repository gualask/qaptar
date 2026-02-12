use std::path::Path;

use crate::domain::{AudioSpec, MicMode, RecordingControls};

#[cfg(not(windows))]
pub fn record_process_loopback_to_wav(
    _pid: u32,
    _path: &Path,
    _out_spec: AudioSpec,
    _mic_mode: MicMode,
    _controls: &RecordingControls,
) -> Result<(), String> {
    Err("per-app capture is only supported on Windows (for now)".to_string())
}

#[cfg(windows)]
const COMPONENT: &str = "per_app";

#[cfg(windows)]
pub fn record_process_loopback_to_wav(
    pid: u32,
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    render_device_id: Option<&str>,
    controls: &RecordingControls,
) -> Result<(), String> {
    record_process_loopback_to_wav_impl(pid, path, out_spec, mic_mode, render_device_id, controls)
}

#[cfg(windows)]
fn record_process_loopback_to_wav_impl(
    pid: u32,
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    render_device_id: Option<&str>,
    controls: &RecordingControls,
) -> Result<(), String> {
    use crate::infrastructure::windows::recording::activation;
    use crate::infrastructure::windows::recording::wasapi;

    use windows::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    };

    struct HandleGuard(windows::Win32::Foundation::HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }

    let _com = crate::infrastructure::windows::com::ComMtaGuard::new()?;
    let pid_s = pid.to_string();
    crate::shared::diagnostic::debug_log::event(
        "debug",
        COMPONENT,
        "starting_capture",
        &[("pid", pid_s.as_str())],
    );
    let client = activation::activate_process_loopback_audio_client(pid)?;
    crate::shared::diagnostic::debug_log::event(
        "debug",
        COMPONENT,
        "activated_process_loopback",
        &[],
    );

    // The process-loopback IAudioClient may not implement GetMixFormat (E_NOTIMPL).
    // Use the selected render device's mix format instead, and initialize the process-loopback
    // client with it.
    let render_fmt = {
        use windows::Win32::Media::Audio::{IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator};
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
                .map_err(|e| format!("CoCreateInstance(MMDeviceEnumerator) failed: {e:?}"))?;

        let device = crate::infrastructure::windows::render_devices::resolve_render_device(
            &enumerator,
            render_device_id,
        )?;

        let render_client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }
            .map_err(|e| format!("render Activate(IAudioClient) failed: {e:?}"))?;

        crate::shared::diagnostic::debug_log::event(
            "debug",
            COMPONENT,
            "query_render_device_mix_format",
            &[("render_device_id", render_device_id.unwrap_or("<default>"))],
        );
        let mix = wasapi::get_mix_format_ptr(&render_client)?;
        let fmt = unsafe { wasapi::parse_waveformatex_to_capture_format(mix.ptr)? };
        crate::shared::diagnostic::debug_log::event(
            "debug",
            COMPONENT,
            "initialize_process_client_with_render_mix_format",
            &[],
        );
        let use_event_callback = mic_mode != MicMode::Off;
        wasapi::initialize_shared_client(&client, mix.ptr, true, use_event_callback)?;
        fmt
    };

    // Best-effort liveness check: if the target process terminates, stop recording cleanly.
    // This prevents long "silent" recordings when capturing a per-process loopback stream.
    let process_handle = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            pid,
        )
        .ok()
    };
    let (process_handle, liveness_thread) = if let Some(h) = process_handle {
        if h.is_invalid() {
            (None, None)
        } else {
            let h_raw = h.0 as usize;
            let stop_in_thread = controls.stop.clone();
            let thread_handle = std::thread::spawn(move || loop {
                if stop_in_thread.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                let h = windows::Win32::Foundation::HANDLE(h_raw as *mut std::ffi::c_void);
                let wait = unsafe { WaitForSingleObject(h, 250) };
                match wait {
                    WAIT_OBJECT_0 => {
                        stop_in_thread.store(true, std::sync::atomic::Ordering::SeqCst);
                        break;
                    }
                    WAIT_TIMEOUT => {}
                    _ => break,
                }
            });

            (Some(HandleGuard(h)), Some(thread_handle))
        }
    } else {
        (None, None)
    };

    let gate = [pid];
    let result = wasapi::record_initialized_shared_client_to_wav(
        &client,
        path,
        out_spec,
        mic_mode,
        Some(&gate),
        controls,
        render_fmt,
    );

    // Ensure the liveness thread exits and the handle is released.
    if let Some(t) = liveness_thread {
        // If recording ended for any reason, request stop so the watcher can exit.
        // (It may still be waiting with a timeout.)
        controls
            .stop
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = t.join();
    }
    drop(process_handle);

    result
}
