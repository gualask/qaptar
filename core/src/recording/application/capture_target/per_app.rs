use crate::recording::application::ports::{ProcessLoopbackPort, ProcessesPort};
use crate::recording::domain::match_candidates::SelectionMatcher;
use crate::recording::domain::{AppSelector, CaptureError};
use crate::shared::kernel::error::{AppError, AppResult};

pub struct Deps<'a> {
    pub processes: &'a dyn ProcessesPort,
    pub process_loopback: Option<&'a dyn ProcessLoopbackPort>,
}

pub fn resolve_per_app_pid(
    deps: &Deps<'_>,
    selection: &AppSelector,
    render_device_id: Option<&str>,
) -> AppResult<u32> {
    // Without a wait, active audio is a preference, not a prerequisite.
    let (processes, playing) = match deps.processes.audio_snapshot(render_device_id) {
        Ok(snapshot) => (snapshot.processes, snapshot.playing),
        Err(_) => (deps.processes.list_processes()?, Vec::new()),
    };
    let matcher = SelectionMatcher::from_selection(selection);
    let candidates = matcher.collect_candidate_pids(&processes);
    candidates
        .iter()
        .copied()
        .find(|pid| playing.contains(pid))
        .or_else(|| candidates.first().copied())
        .ok_or_else(|| AppError::from_rule(CaptureError::AppNotRunning))
}

pub fn resolve_per_app_pid_wait_for_audio(
    deps: &Deps<'_>,
    selection: &AppSelector,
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
