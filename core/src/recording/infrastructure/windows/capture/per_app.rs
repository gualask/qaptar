use std::path::Path;

use crate::recording::domain::{MicMode, RecordingControls};
use crate::shared::audio::AudioSpec;

#[cfg(not(windows))]
/// Stub for non-Windows builds.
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
const RENDER_STREAM_ALL_ZERO_TAG: &str = "render_stream_all_zero";

#[cfg(windows)]
/// Candidate PID set used by mic auto-gate when capturing a process tree.
struct MicGateCandidates {
    pids: Vec<u32>,
    root_pid: u32,
    strategy: &'static str,
}

#[cfg(windows)]
/// RAII handle closer for process liveness watcher.
struct HandleGuard(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for HandleGuard {
    /// Ensures process HANDLE is always closed when guard leaves scope.
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(windows)]
/// Records loopback audio for a specific process and optionally mixes mic input.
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
/// Windows implementation entry point for per-process loopback recording.
fn record_process_loopback_to_wav_impl(
    pid: u32,
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    render_device_id: Option<&str>,
    controls: &RecordingControls,
) -> Result<(), String> {
    use crate::recording::infrastructure::windows::capture::activation;
    use crate::recording::infrastructure::windows::capture::wasapi;
    use std::sync::atomic::Ordering;

    let _com = crate::recording::infrastructure::windows::com::ComMtaGuard::new()?;
    let pid_s = pid.to_string();
    let mic_gate_candidates = collect_and_log_mic_gate_candidates(pid, mic_mode, pid_s.as_str());

    let mut attempts: Vec<Option<&str>> = vec![render_device_id];
    if render_device_id.is_none() {
        attempts.push(Some("communications"));
    }

    let mut first_attempt_error: Option<String> = None;

    for attempt_device_id in attempts {
        let device_label = attempt_device_id.unwrap_or("<default>");
        crate::shared::kernel::diagnostic::debug_log::event(
            "debug",
            COMPONENT,
            "starting_capture",
            &[("pid", pid_s.as_str()), ("render_device_id", device_label)],
        );

        let client = activation::activate_process_loopback_audio_client(pid)?;
        crate::shared::kernel::diagnostic::debug_log::event(
            "debug",
            COMPONENT,
            "activated_process_loopback",
            &[("render_device_id", device_label)],
        );

        let render_fmt = resolve_render_format_and_init_process_client(&client, attempt_device_id)?;

        let result = run_with_process_liveness_watcher(pid, controls, || {
            wasapi::record_initialized_shared_client_to_wav(
                &client,
                wasapi::RecordingRequest {
                    path,
                    out_spec,
                    mic_mode,
                    mic_gate_pids: mic_gate_candidates.as_ref().map(|c| c.pids.as_slice()),
                    controls,
                },
                render_fmt,
            )
        });

        match result {
            Ok(()) => return Ok(()),
            Err(err)
                if render_device_id.is_none()
                    && attempt_device_id.is_none()
                    && is_render_stream_all_zero_error(err.as_str())
                    && !controls.stop.load(Ordering::Relaxed) =>
            {
                crate::shared::kernel::diagnostic::debug_log::event(
                    "debug",
                    COMPONENT,
                    "retry_capture_with_communications_endpoint",
                    &[("reason", err.as_str())],
                );
                first_attempt_error = Some(err);
            }
            Err(err) => {
                if let Some(first_err) = first_attempt_error {
                    return Err(format!(
                        "{first_err}; retry on communications endpoint failed: {err}"
                    ));
                }
                return Err(err);
            }
        }
    }

    Err(first_attempt_error.unwrap_or_else(|| "capture attempt failed".to_string()))
}

#[cfg(windows)]
/// Builds and logs PID candidates for mic auto-gate mode.
fn collect_and_log_mic_gate_candidates(
    selected_pid: u32,
    mic_mode: MicMode,
    selected_pid_s: &str,
) -> Option<MicGateCandidates> {
    if mic_mode != MicMode::Auto {
        return None;
    }

    let candidates = collect_mic_gate_candidate_pids(selected_pid);
    let gate_count_s = candidates.pids.len().to_string();
    let gate_first_s = candidates
        .pids
        .first()
        .copied()
        .unwrap_or(selected_pid)
        .to_string();
    let gate_root_s = candidates.root_pid.to_string();
    crate::shared::kernel::diagnostic::debug_log::event(
        "debug",
        COMPONENT,
        "mic_gate_candidates",
        &[
            ("selected_pid", selected_pid_s),
            ("candidate_count", gate_count_s.as_str()),
            ("first_candidate_pid", gate_first_s.as_str()),
            ("root_pid", gate_root_s.as_str()),
            ("strategy", candidates.strategy),
        ],
    );
    Some(candidates)
}

#[cfg(windows)]
/// Resolves render mix format from selected endpoint and initializes process loopback client.
fn resolve_render_format_and_init_process_client(
    client: &windows::Win32::Media::Audio::IAudioClient,
    render_device_id: Option<&str>,
) -> Result<crate::recording::infrastructure::windows::capture::wasapi::CaptureFormat, String> {
    use crate::recording::infrastructure::windows::capture::wasapi;
    use windows::Win32::Media::Audio::{IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

    let use_event_callback = true;

    // First preference: process-loopback client's own mix format.
    // On some systems this is required to avoid silent capture.
    match wasapi::get_mix_format_ptr(client) {
        Ok(process_mix) => {
            let process_fmt =
                unsafe { wasapi::parse_waveformatex_to_capture_format(process_mix.ptr)? };
            crate::shared::kernel::diagnostic::debug_log::event(
                "debug",
                COMPONENT,
                "initialize_process_client_with_process_mix_format",
                &[],
            );
            match wasapi::initialize_shared_client(
                client,
                process_mix.ptr,
                false,
                use_event_callback,
            ) {
                Ok(()) => return Ok(process_fmt),
                Err(process_mix_err) => {
                    crate::shared::kernel::diagnostic::debug_log::event(
                        "debug",
                        COMPONENT,
                        "initialize_process_client_process_mix_failed",
                        &[("error", process_mix_err.as_str())],
                    );
                }
            }
        }
        Err(_) => {
            crate::shared::kernel::diagnostic::debug_log::event(
                "debug",
                COMPONENT,
                "process_mix_format_unavailable",
                &[],
            );
        }
    }

    // Fallback: selected render endpoint mix format.
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(|e| format!("CoCreateInstance(MMDeviceEnumerator) failed: {e:?}"))?;

    let device = crate::recording::infrastructure::windows::render_devices::resolve_render_device(
        &enumerator,
        render_device_id,
    )?;

    let render_client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }
        .map_err(|e| format!("render Activate(IAudioClient) failed: {e:?}"))?;

    crate::shared::kernel::diagnostic::debug_log::event(
        "debug",
        COMPONENT,
        "query_render_device_mix_format",
        &[("render_device_id", render_device_id.unwrap_or("<default>"))],
    );
    let render_mix = wasapi::get_mix_format_ptr(&render_client)?;
    let render_fmt = unsafe { wasapi::parse_waveformatex_to_capture_format(render_mix.ptr)? };
    crate::shared::kernel::diagnostic::debug_log::event(
        "debug",
        COMPONENT,
        "initialize_process_client_with_render_mix_format",
        &[],
    );

    // Try without LOOPBACK first (process-loopback is already selected at activation time).
    // Some systems still require LOOPBACK at Initialize; retry with LOOPBACK for compatibility.
    if let Err(first_err) =
        wasapi::initialize_shared_client(client, render_mix.ptr, false, use_event_callback)
    {
        crate::shared::kernel::diagnostic::debug_log::event(
            "debug",
            COMPONENT,
            "initialize_process_client_retry_with_loopback_flag",
            &[("first_error", first_err.as_str())],
        );
        wasapi::initialize_shared_client(client, render_mix.ptr, true, use_event_callback).map_err(
            |second_err| {
                format!(
                    "process-loopback Initialize failed without LOOPBACK ({first_err}) and with LOOPBACK ({second_err})"
                )
            },
        )?;
    }
    Ok(render_fmt)
}

#[cfg(windows)]
fn is_render_stream_all_zero_error(err: &str) -> bool {
    err.contains(RENDER_STREAM_ALL_ZERO_TAG)
}

#[cfg(windows)]
/// Runs recording with a best-effort watcher that stops when target PID exits.
fn run_with_process_liveness_watcher<F>(
    pid: u32,
    controls: &RecordingControls,
    run: F,
) -> Result<(), String>
where
    F: FnOnce() -> Result<(), String>,
{
    let watcher_stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    // Best-effort liveness check: if the target process terminates, stop recording cleanly.
    // This prevents long "silent" recordings when capturing a per-process loopback stream.
    let (process_handle, liveness_thread) = spawn_process_liveness_watcher(
        pid,
        controls.stop.clone(),
        std::sync::Arc::clone(&watcher_stop),
    );

    let result = run();

    // Ensure the liveness thread exits and the handle is released.
    if let Some(t) = liveness_thread {
        // Recording ended for this attempt: stop watcher thread without mutating user stop flag.
        watcher_stop.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = t.join();
    }
    drop(process_handle);

    result
}

#[cfg(windows)]
/// Starts a best-effort watcher that sets stop=true when target PID exits.
fn spawn_process_liveness_watcher(
    pid: u32,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    watcher_stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> (Option<HandleGuard>, Option<std::thread::JoinHandle<()>>) {
    use windows::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };

    let Some(handle) = (unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            pid,
        )
        .ok()
    }) else {
        return (None, None);
    };
    if handle.is_invalid() {
        return (None, None);
    }

    let h_raw = handle.0 as usize;
    let thread_handle = std::thread::spawn(move || {
        loop {
            if watcher_stop.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }

            let h = windows::Win32::Foundation::HANDLE(h_raw as *mut std::ffi::c_void);
            let wait = unsafe { WaitForSingleObject(h, 250) };
            if wait == WAIT_OBJECT_0 {
                stop.store(true, std::sync::atomic::Ordering::SeqCst);
                break;
            }
            if wait != WAIT_TIMEOUT {
                break;
            }
        }
    });

    (Some(HandleGuard(handle)), Some(thread_handle))
}

#[cfg(windows)]
/// Collects same-identity processes rooted in the selected process tree.
fn collect_mic_gate_candidate_pids(selected_pid: u32) -> MicGateCandidates {
    use std::collections::{HashMap, HashSet};

    let processes = match crate::recording::infrastructure::windows::processes::list_processes() {
        Ok(v) => v,
        Err(_) => {
            return MicGateCandidates {
                pids: vec![selected_pid],
                root_pid: selected_pid,
                strategy: "fallback_selected_pid",
            };
        }
    };
    let Some(selected) = processes.iter().find(|p| p.pid == selected_pid) else {
        return MicGateCandidates {
            pids: vec![selected_pid],
            root_pid: selected_pid,
            strategy: "fallback_selected_pid",
        };
    };

    let same_identity =
        |entry: &crate::recording::infrastructure::windows::processes::ProcessEntry| -> bool {
            if let Some(selected_exe_path) = selected.exe_path.as_deref() {
                if entry
                    .exe_path
                    .as_deref()
                    .is_some_and(|path| path.eq_ignore_ascii_case(selected_exe_path))
                {
                    return true;
                }
            }
            entry.name.eq_ignore_ascii_case(selected.name.as_str())
        };

    let by_pid: HashMap<u32, &crate::recording::infrastructure::windows::processes::ProcessEntry> =
        processes.iter().map(|p| (p.pid, p)).collect();
    let mut by_parent: HashMap<u32, Vec<u32>> = HashMap::new();
    for p in &processes {
        by_parent.entry(p.parent_pid).or_default().push(p.pid);
    }

    // Find the highest ancestor that still matches the selected app identity.
    let mut root_pid = selected_pid;
    let mut cursor = selected_pid;
    while let Some(current) = by_pid.get(&cursor) {
        let parent_pid = current.parent_pid;
        let Some(parent) = by_pid.get(&parent_pid) else {
            break;
        };
        if parent_pid == 0 || parent_pid == cursor || !same_identity(parent) {
            break;
        }
        root_pid = parent_pid;
        cursor = parent_pid;
    }

    // Collect only processes in the selected process tree branch that match the app identity.
    let mut visited: HashSet<u32> = HashSet::new();
    let mut stack = vec![root_pid];
    let mut candidates: Vec<u32> = Vec::new();
    while let Some(pid) = stack.pop() {
        if !visited.insert(pid) {
            continue;
        }
        let Some(entry) = by_pid.get(&pid) else {
            continue;
        };
        if same_identity(entry) {
            candidates.push(pid);
        }
        if let Some(children) = by_parent.get(&pid) {
            stack.extend(children.iter().copied());
        }
    }

    if candidates.is_empty() || !candidates.contains(&selected_pid) {
        candidates.push(selected_pid);
    }
    candidates.sort_unstable();
    candidates.dedup();

    MicGateCandidates {
        pids: candidates,
        root_pid,
        strategy: "same_identity_in_selected_tree",
    }
}
