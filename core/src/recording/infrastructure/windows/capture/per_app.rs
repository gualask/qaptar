use std::path::Path;

use crate::recording::domain::{MicMode, RecordingControls};
use crate::shared::audio::AudioSpec;

const COMPONENT: &str = "per_app";

/// Candidate PID set used by mic auto-gate when capturing a process tree.
struct MicGateCandidates {
    pids: Vec<u32>,
    root_pid: u32,
    strategy: &'static str,
}

/// RAII handle closer for process liveness watcher.
struct HandleGuard(windows::Win32::Foundation::HANDLE);

impl Drop for HandleGuard {
    /// Ensures process HANDLE is always closed when guard leaves scope.
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// Records loopback audio for a specific process and optionally mixes mic input.
pub fn record_process_loopback_to_wav(
    pid: u32,
    path: &Path,
    out_spec: AudioSpec,
    mic_mode: MicMode,
    controls: &RecordingControls,
) -> Result<(), String> {
    use crate::recording::infrastructure::windows::capture::activation;
    use crate::recording::infrastructure::windows::capture::wasapi;

    let _com = crate::recording::infrastructure::windows::com::ComMtaGuard::new()?;
    let pid_s = pid.to_string();
    let mic_gate_candidates = collect_and_log_mic_gate_candidates(pid, mic_mode, pid_s.as_str());

    crate::recording::application::DEBUG_LOG.event(
        "debug",
        COMPONENT,
        "starting_capture",
        &[("pid", pid_s.as_str())],
    );
    let client = activation::activate_process_loopback_audio_client(pid)?;
    crate::recording::application::DEBUG_LOG.event(
        "debug",
        COMPONENT,
        "activated_process_loopback",
        &[],
    );

    run_with_process_liveness_watcher(pid, controls, || {
        wasapi::record_process_loopback_to_wav(
            &client,
            wasapi::RecordingRequest {
                path,
                out_spec,
                mic_mode,
                mic_gate_pids: mic_gate_candidates.as_ref().map(|c| c.pids.as_slice()),
                controls,
            },
        )
    })
}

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
    crate::recording::application::DEBUG_LOG.event(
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
            if let Some(selected_exe_path) = selected.exe_path.as_deref()
                && entry
                    .exe_path
                    .as_deref()
                    .is_some_and(|path| path.eq_ignore_ascii_case(selected_exe_path))
            {
                return true;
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
