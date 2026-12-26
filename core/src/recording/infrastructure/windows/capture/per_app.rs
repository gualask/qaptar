use std::path::Path;

use crate::recording::domain::{MicMode, ProcessInfo, ProcessTree, RecordingControls};
use crate::recording::infrastructure::windows::processes::list_processes;
use crate::shared::audio::AudioSpec;

const COMPONENT: &str = "per_app";

/// Candidate PID set used by mic auto-gate when capturing a process tree.
struct MicGateCandidates {
    pids: Vec<u32>,
    root_pid: u32,
    strategy: &'static str,
}

impl MicGateCandidates {
    /// Without a snapshot that holds the selected process, only that process.
    fn only(selected_pid: u32) -> Self {
        Self {
            pids: vec![selected_pid],
            root_pid: selected_pid,
            strategy: "fallback_selected_pid",
        }
    }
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

    let com = crate::recording::infrastructure::windows::com::ComMtaGuard::new()?;
    let pid_s = pid.to_string();
    let mic_gate_candidates = collect_and_log_mic_gate_candidates(pid, mic_mode, pid_s.as_str());

    crate::recording::application::DEBUG_LOG.event(
        "debug",
        COMPONENT,
        "starting_capture",
        &[("pid", pid_s.as_str())],
    );
    let client = activation::activate_process_loopback_audio_client(&com, pid)?;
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

    let candidates = match list_processes() {
        Ok(processes) => mic_gate_candidates(selected_pid, &processes),
        Err(_) => MicGateCandidates::only(selected_pid),
    };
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

/// The processes of the selected app around the selected one: those under the
/// highest ancestor that is still the same app.
fn mic_gate_candidates(selected_pid: u32, processes: &[ProcessInfo]) -> MicGateCandidates {
    let tree = ProcessTree::new(processes);
    let Some(selected) = tree.get(selected_pid) else {
        return MicGateCandidates::only(selected_pid);
    };
    let same_app = |pid: &u32| {
        tree.get(*pid)
            .is_some_and(|process| is_same_app(process, selected))
    };

    let root_pid = tree
        .lineage(selected_pid)
        .into_iter()
        .take_while(same_app)
        .last()
        .unwrap_or(selected_pid);
    let pids = tree
        .with_descendants(&[root_pid])
        .into_iter()
        .filter(same_app)
        .collect();
    MicGateCandidates {
        pids,
        root_pid,
        strategy: "same_identity_in_selected_tree",
    }
}

/// Whether two processes run the same executable, or have the same name.
fn is_same_app(process: &ProcessInfo, selected: &ProcessInfo) -> bool {
    let same_exe = match (&process.exe_path, &selected.exe_path) {
        (Some(path), Some(selected_path)) => path.eq_ignore_ascii_case(selected_path),
        _ => false,
    };
    same_exe || process.name.eq_ignore_ascii_case(&selected.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(pid: u32, parent_pid: u32, name: &str) -> ProcessInfo {
        ProcessInfo {
            pid,
            parent_pid,
            name: name.into(),
            exe_path: None,
        }
    }

    #[test]
    fn candidates_are_the_same_app_under_its_highest_ancestor() {
        let processes = [
            process(10, 0, "explorer.exe"),
            process(20, 10, "Meeting.exe"),
            process(21, 20, "meeting.exe"),
            process(22, 20, "crashpad.exe"),
            process(23, 22, "meeting.exe"),
            process(30, 10, "meeting.exe"),
        ];
        let candidates = mic_gate_candidates(21, &processes);
        assert_eq!(candidates.root_pid, 20);
        assert_eq!(candidates.pids, [20, 21, 23]);
    }

    #[test]
    fn cyclic_parent_links_cannot_trap_auto_mic_startup() {
        let processes =
            [(1, 2), (2, 1), (3, 1), (4, 0)].map(|(pid, parent)| process(pid, parent, "a.exe"));
        let candidates = mic_gate_candidates(1, &processes);
        assert_eq!(candidates.pids, [1, 2, 3]);
    }

    #[test]
    fn a_process_missing_from_the_snapshot_is_its_own_candidate() {
        let candidates = mic_gate_candidates(7, &[process(1, 0, "a.exe")]);
        assert_eq!(candidates.pids, [7]);
        assert_eq!(candidates.strategy, "fallback_selected_pid");
    }
}
