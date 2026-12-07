use crate::recording::application::ports::AudioSessionsPort;
use crate::recording::application::ports::ProcessLoopbackPort;
use crate::recording::application::ports::ProcessesPort;
use crate::recording::domain::CaptureError;
use crate::recording::domain::match_candidates;
use crate::shared::kernel::error::{AppError, AppResult};

pub struct Deps<'a> {
    pub processes: &'a dyn ProcessesPort,
    pub audio_sessions: &'a dyn AudioSessionsPort,
    pub process_loopback: &'a dyn ProcessLoopbackPort,
}

pub fn resolve_per_app_pid(
    deps: &Deps<'_>,
    selection: &crate::recording::domain::AppSelector,
    render_device_id: Option<&str>,
) -> AppResult<u32> {
    let processes = deps.processes.list_processes()?;
    let active = deps
        .audio_sessions
        .list_active_audio_session_pids(render_device_id)
        .unwrap_or_else(|_| Vec::new());
    let active_set: std::collections::HashSet<u32> = active.into_iter().collect();

    let matcher = match_candidates::SelectionMatcher::from_selection(selection);
    let candidates = matcher.collect_candidate_pids(&processes);
    if candidates.is_empty() {
        return Err(AppError::from_rule(CaptureError::AppNotRunning));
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
    selection: &crate::recording::domain::AppSelector,
    render_device_id: Option<&str>,
    stop: &std::sync::atomic::AtomicBool,
) -> AppResult<Option<u32>> {
    super::wait_for_audio::resolve_per_app_pid_wait_for_audio(
        deps,
        selection,
        render_device_id,
        stop,
    )
}
