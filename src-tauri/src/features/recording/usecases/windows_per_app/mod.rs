#[cfg(windows)]
mod match_candidates;
#[cfg(windows)]
mod wait_for_audio;

#[cfg(windows)]
use crate::shared::error::{AppError, AppResult};

#[cfg(windows)]
use crate::features::recording::ports::AudioSessionsPort;
#[cfg(windows)]
use crate::features::recording::ports::ProcessLoopbackPort;
#[cfg(windows)]
use crate::features::recording::ports::ProcessesPort;

#[cfg(windows)]
pub struct Deps<'a> {
    pub processes: &'a dyn ProcessesPort,
    pub audio_sessions: &'a dyn AudioSessionsPort,
    pub process_loopback: &'a dyn ProcessLoopbackPort,
}

#[cfg(not(windows))]
pub struct Deps<'a> {
    pub(crate) _phantom: std::marker::PhantomData<&'a ()>,
}

#[cfg(windows)]
pub fn resolve_windows_per_app_pid(
    deps: &Deps<'_>,
    selection: &crate::domain::AppSelection,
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

#[cfg(windows)]
pub fn resolve_windows_per_app_pid_wait_for_audio(
    deps: &Deps<'_>,
    selection: &crate::domain::AppSelection,
    render_device_id: Option<&str>,
    stop: &std::sync::atomic::AtomicBool,
) -> AppResult<Option<u32>> {
    wait_for_audio::resolve_windows_per_app_pid_wait_for_audio(
        deps,
        selection,
        render_device_id,
        stop,
    )
}
