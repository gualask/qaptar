mod match_candidates;
mod wait_for_audio;

use crate::features::recording::ports::AudioSessionsPort;
use crate::features::recording::ports::ProcessLoopbackPort;
use crate::features::recording::ports::ProcessesPort;
use crate::shared::kernel::error::{AppError, AppResult};

pub struct Deps<'a> {
    pub processes: &'a dyn ProcessesPort,
    pub audio_sessions: &'a dyn AudioSessionsPort,
    pub process_loopback: &'a dyn ProcessLoopbackPort,
}

pub fn resolve_per_app_pid(
    deps: &Deps<'_>,
    selection: &crate::features::recording::domain::AppSelector,
) -> AppResult<u32> {
    let processes = deps.processes.list_processes()?;
    let active = deps
        .audio_sessions
        .list_active_audio_session_pids()
        .unwrap_or_else(|_| Vec::new());
    let active_set: std::collections::HashSet<u32> = active.into_iter().collect();

    let matcher = match_candidates::SelectionMatcher::from_selection(selection);
    let candidates = matcher.collect_candidate_pids(&processes);
    if candidates.is_empty() {
        return Err(AppError::not_found(
            "selected app not found (is it running?)",
        ));
    }

    if let Some(pid) = candidates
        .iter()
        .copied()
        .find(|pid| active_set.contains(pid))
    {
        return Ok(pid);
    }

    Ok(candidates[0])
}

pub fn resolve_per_app_pid_wait_for_audio(
    deps: &Deps<'_>,
    selection: &crate::features::recording::domain::AppSelector,
    render_device_id: Option<&str>,
    stop: &std::sync::atomic::AtomicBool,
) -> AppResult<Option<u32>> {
    wait_for_audio::resolve_per_app_pid_wait_for_audio(deps, selection, render_device_id, stop)
}
