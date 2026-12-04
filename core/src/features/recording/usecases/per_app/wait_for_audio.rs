use std::sync::atomic::AtomicBool;

use crate::features::recording::domain::AppSelector;
use crate::features::recording::dto::ProcessInfo;
use crate::shared::kernel::error::{AppError, AppResult};

use super::match_candidates::SelectionMatcher;
use super::Deps;

const COMPONENT: &str = "per_app";

pub(super) fn resolve_per_app_pid_wait_for_audio(
    deps: &Deps<'_>,
    selection: &AppSelector,
    render_device_id: Option<&str>,
    stop: &AtomicBool,
) -> AppResult<Option<u32>> {
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    crate::features::recording::usecases::recording_start::validate_app_selector_for_capture(
        selection,
    )?;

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
        let parent_index = build_parent_index(&processes);
        let children_index = build_children_index(&processes);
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
        let metered_pids = expand_with_descendants(&filtered, &children_index);

        if let Some((peak_pid, peak)) = deps
            .audio_sessions
            .best_session_peak_pid(render_device_id, &metered_pids)?
        {
            if peak >= PEAK_THRESHOLD {
                let Some(capture_pid) =
                    map_peak_pid_to_capture_pid(peak_pid, &filtered_set, &parent_index)
                else {
                    std::thread::sleep(Duration::from_millis(POLL_MS));
                    continue;
                };
                let peak_pid_s = peak_pid.to_string();
                let capture_pid_s = capture_pid.to_string();
                let peak_s = format!("{peak:.6}");
                crate::shared::kernel::diagnostic::debug_log::event(
                    "debug",
                    COMPONENT,
                    "candidate_pid_selected",
                    &[
                        ("peak_pid", peak_pid_s.as_str()),
                        ("capture_pid", capture_pid_s.as_str()),
                        ("peak", peak_s.as_str()),
                    ],
                );

                match deps
                    .process_loopback
                    .probe_activation(capture_pid, Duration::from_secs(2))
                {
                    Ok(()) => return Ok(Some(capture_pid)),
                    Err(e) => {
                        let pid_s = capture_pid.to_string();
                        let error_s = e.to_string();
                        crate::shared::kernel::diagnostic::debug_log::event(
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

fn build_parent_index(processes: &[ProcessInfo]) -> std::collections::HashMap<u32, u32> {
    processes.iter().map(|p| (p.pid, p.parent_pid)).collect()
}

fn build_children_index(processes: &[ProcessInfo]) -> std::collections::HashMap<u32, Vec<u32>> {
    let mut by_parent: std::collections::HashMap<u32, Vec<u32>> = std::collections::HashMap::new();
    for p in processes {
        by_parent.entry(p.parent_pid).or_default().push(p.pid);
    }
    by_parent
}

fn expand_with_descendants(
    root_pids: &[u32],
    children_index: &std::collections::HashMap<u32, Vec<u32>>,
) -> Vec<u32> {
    let mut visited: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut stack: Vec<u32> = root_pids.to_vec();

    while let Some(pid) = stack.pop() {
        if !visited.insert(pid) {
            continue;
        }
        if let Some(children) = children_index.get(&pid) {
            stack.extend(children.iter().copied());
        }
    }

    let mut expanded: Vec<u32> = visited.into_iter().collect();
    expanded.sort_unstable();
    expanded
}

fn map_peak_pid_to_capture_pid(
    peak_pid: u32,
    selected_roots: &std::collections::HashSet<u32>,
    parent_index: &std::collections::HashMap<u32, u32>,
) -> Option<u32> {
    let mut visited: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut cursor = peak_pid;
    let mut highest_selected: Option<u32> = None;
    while visited.insert(cursor) {
        if selected_roots.contains(&cursor) {
            highest_selected = Some(cursor);
        }

        let Some(parent_pid) = parent_index.get(&cursor).copied() else {
            break;
        };
        if parent_pid == 0 || parent_pid == cursor {
            break;
        }
        cursor = parent_pid;
    }

    highest_selected
}

#[cfg(test)]
mod tests {
    use super::{
        build_children_index, build_parent_index, expand_with_descendants,
        map_peak_pid_to_capture_pid,
    };
    use crate::features::recording::dto::ProcessInfo;

    fn proc(pid: u32, parent_pid: u32) -> ProcessInfo {
        ProcessInfo {
            pid,
            parent_pid,
            name: format!("p{pid}"),
            exe_path: None,
        }
    }

    #[test]
    fn expands_descendants_and_maps_peak_back_to_selected_root() {
        let processes = vec![
            proc(100, 0),
            proc(110, 100),
            proc(120, 100),
            proc(130, 120),
            proc(200, 0),
        ];
        let children = build_children_index(&processes);
        let expanded = expand_with_descendants(&[100], &children);

        assert_eq!(expanded, vec![100, 110, 120, 130]);

        let parent = build_parent_index(&processes);
        let selected_roots: std::collections::HashSet<u32> = [100].into_iter().collect();
        let mapped = map_peak_pid_to_capture_pid(130, &selected_roots, &parent);

        assert_eq!(mapped, Some(100));
    }

    #[test]
    fn returns_none_when_peak_is_not_under_selected_roots() {
        let processes = vec![proc(10, 0), proc(11, 10), proc(50, 0), proc(60, 50)];
        let parent = build_parent_index(&processes);
        let selected_roots: std::collections::HashSet<u32> = [11].into_iter().collect();

        assert_eq!(
            map_peak_pid_to_capture_pid(60, &selected_roots, &parent),
            None
        );
    }

    #[test]
    fn prefers_highest_selected_ancestor_for_capture_scope() {
        let processes = vec![proc(100, 0), proc(110, 100), proc(120, 110), proc(130, 120)];
        let parent = build_parent_index(&processes);
        let selected_roots: std::collections::HashSet<u32> = [110, 120].into_iter().collect();

        assert_eq!(
            map_peak_pid_to_capture_pid(120, &selected_roots, &parent),
            Some(110)
        );
    }
}
