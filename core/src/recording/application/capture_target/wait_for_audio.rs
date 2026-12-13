use std::sync::atomic::AtomicBool;

use crate::recording::domain::{AppSelector, ProcessTree};
use crate::shared::kernel::error::{AppError, AppResult};

use super::per_app::Deps;
use crate::recording::domain::match_candidates::SelectionMatcher;

const COMPONENT: &str = "per_app";

pub(super) fn resolve_per_app_pid_wait_for_audio(
    deps: &Deps<'_>,
    selection: &AppSelector,
    render_device_id: Option<&str>,
    stop: &AtomicBool,
) -> AppResult<Option<u32>> {
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    crate::recording::domain::validate_app_selector_for_capture(selection)?;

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
        let tree = ProcessTree::new(&processes);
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

        let filtered_set: std::collections::HashSet<u32> = filtered.iter().copied().collect();
        let metered_pids = tree.with_descendants(&filtered);

        if let Some((peak_pid, peak)) = deps
            .audio_sessions
            .best_session_peak_pid(render_device_id, &metered_pids)?
            && peak >= PEAK_THRESHOLD
        {
            let Some(capture_pid) = map_peak_pid_to_capture_pid(peak_pid, &filtered_set, &tree)
            else {
                std::thread::sleep(Duration::from_millis(POLL_MS));
                continue;
            };
            let peak_pid_s = peak_pid.to_string();
            let capture_pid_s = capture_pid.to_string();
            let peak_s = format!("{peak:.6}");
            crate::recording::application::DEBUG_LOG.event(
                "debug",
                COMPONENT,
                "candidate_pid_selected",
                &[
                    ("peak_pid", peak_pid_s.as_str()),
                    ("capture_pid", capture_pid_s.as_str()),
                    ("peak", peak_s.as_str()),
                ],
            );

            match deps.process_loopback.probe_activation(capture_pid) {
                Ok(()) => return Ok(Some(capture_pid)),
                Err(e) => {
                    let pid_s = capture_pid.to_string();
                    let error_s = e.to_string();
                    crate::recording::application::DEBUG_LOG.event(
                        "debug",
                        COMPONENT,
                        "activation_probe_failed",
                        &[
                            ("pid", pid_s.as_str()),
                            ("peak_pid", peak_pid_s.as_str()),
                            ("error", error_s.as_str()),
                        ],
                    );
                    bad_pids.insert(capture_pid);
                    failed_activations = failed_activations.saturating_add(1);
                    first_activation_failure.get_or_insert_with(Instant::now);

                    if failed_activations >= 5
                        && let Some(t0) = first_activation_failure
                        && t0.elapsed() >= Duration::from_secs(10)
                    {
                        return Err(AppError::infrastructure(
                            "per-app capture",
                            "audio was detected but Windows refused process-loopback activation for the matching process. Try selecting a different window/app, or enable 'only apps with active audio'.",
                        ));
                    }
                }
            }
        }

        std::thread::sleep(Duration::from_millis(POLL_MS));
    }
}

/// The highest selected process above the one that plays, whose loopback
/// takes in all of its tree.
fn map_peak_pid_to_capture_pid(
    peak_pid: u32,
    selected_roots: &std::collections::HashSet<u32>,
    tree: &ProcessTree<'_>,
) -> Option<u32> {
    tree.lineage(peak_pid)
        .into_iter()
        .rfind(|pid| selected_roots.contains(pid))
}

#[cfg(test)]
mod tests {
    use super::map_peak_pid_to_capture_pid;
    use crate::recording::domain::{ProcessInfo, ProcessTree};

    fn proc(pid: u32, parent_pid: u32) -> ProcessInfo {
        ProcessInfo {
            pid,
            parent_pid,
            name: format!("p{pid}"),
            exe_path: None,
        }
    }

    #[test]
    fn maps_a_playing_descendant_back_to_the_selected_root() {
        let processes = [proc(100, 0), proc(120, 100), proc(130, 120), proc(200, 0)];
        let tree = ProcessTree::new(&processes);

        assert_eq!(
            map_peak_pid_to_capture_pid(130, &[100].into(), &tree),
            Some(100)
        );
    }

    #[test]
    fn returns_none_when_peak_is_not_under_selected_roots() {
        let processes = [proc(10, 0), proc(11, 10), proc(50, 0), proc(60, 50)];
        let tree = ProcessTree::new(&processes);

        assert_eq!(map_peak_pid_to_capture_pid(60, &[11].into(), &tree), None);
    }

    #[test]
    fn prefers_highest_selected_ancestor_for_capture_scope() {
        let processes = [proc(100, 0), proc(110, 100), proc(120, 110), proc(130, 120)];
        let tree = ProcessTree::new(&processes);

        assert_eq!(
            map_peak_pid_to_capture_pid(120, &[110, 120].into(), &tree),
            Some(110)
        );
    }
}
