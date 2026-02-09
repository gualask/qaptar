use std::sync::atomic::AtomicBool;

use crate::shared::error::{AppError, AppResult};
use crate::domain::AppSelection;

use super::match_candidates::SelectionMatcher;
use super::Deps;

const COMPONENT: &str = "per_app";

pub(super) fn resolve_windows_per_app_pid_wait_for_audio(
    deps: &Deps<'_>,
    selection: &AppSelection,
    render_device_id: Option<&str>,
    stop: &AtomicBool,
) -> AppResult<Option<u32>> {
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    if selection.pid.is_none() && selection.exe_path.is_none() && selection.name.is_none() {
        return Err(AppError::invalid_input(
            "select an app (app capture) or switch to system-mix",
        ));
    }
    if let Some(pid) = selection.pid {
        return Ok(Some(pid));
    }

    let matcher = SelectionMatcher::from_selection(selection);

    let mut last_non_empty_candidates: Vec<u32> = Vec::new();
    let mut bad_pids: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut failed_activations = 0u32;
    let mut first_activation_failure: Option<Instant> = None;
    const POLL_MS: u64 = 100;
    const PEAK_THRESHOLD: f32 = 0.001;

    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }

        let processes = deps.processes.list_processes()?;
        let candidates = matcher.collect_candidate_pids(&processes);

        if !candidates.is_empty() {
            last_non_empty_candidates = candidates.clone();
        }

        let current = if candidates.is_empty() {
            &last_non_empty_candidates
        } else {
            &candidates
        };

        if current.is_empty() {
            std::thread::sleep(Duration::from_millis(POLL_MS));
            continue;
        }

        let filtered: Vec<u32> = current
            .iter()
            .copied()
            .filter(|p| !bad_pids.contains(p))
            .collect();
        if filtered.is_empty() {
            std::thread::sleep(Duration::from_millis(POLL_MS));
            bad_pids.clear();
            continue;
        }

        if let Some((pid, peak)) = deps
            .audio_sessions
            .best_session_peak_pid(render_device_id, &filtered)?
        {
            if peak >= PEAK_THRESHOLD {
                match deps
                    .process_loopback
                    .probe_activation(pid, Duration::from_secs(2))
                {
                    Ok(()) => return Ok(Some(pid)),
                    Err(e) => {
                        let pid_s = pid.to_string();
                        let error_s = e.to_string();
                        crate::shared::diagnostic::debug_log::event(
                            "debug",
                            COMPONENT,
                            "activation_probe_failed",
                            &[("pid", pid_s.as_str()), ("error", error_s.as_str())],
                        );
                        bad_pids.insert(pid);
                        failed_activations = failed_activations.saturating_add(1);
                        first_activation_failure.get_or_insert_with(Instant::now);

                        if failed_activations >= 5 {
                            if let Some(t0) = first_activation_failure {
                                if t0.elapsed() >= Duration::from_secs(10) {
                                    return Err(AppError::infrastructure(
                                        "per-app capture",
                                        "audio was detected but Windows refused process-loopback activation for the matching process. Try selecting a different window/app, or enable 'only apps with active audio'.",
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }

        std::thread::sleep(Duration::from_millis(POLL_MS));
    }
}
