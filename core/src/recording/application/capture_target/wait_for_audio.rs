use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::recording::application::DEBUG_LOG;
use crate::recording::application::ports::ProcessLoopbackPort;
use crate::recording::domain::match_candidates::SelectionMatcher;
use crate::recording::domain::{AppSelector, ProcessTree, validate_app_selector_for_capture};
use crate::shared::kernel::error::{AppError, AppResult};

use super::per_app::Deps;

const COMPONENT: &str = "per_app";

const POLL: Duration = Duration::from_millis(100);
/// A session that peaks lower is silent.
const PEAK_THRESHOLD: f32 = 0.001;

/// The selected process once the app has audio, or `None` if stopped first.
pub(super) fn resolve_per_app_pid_wait_for_audio(
    deps: &Deps<'_>,
    selection: &AppSelector,
    render_device_id: Option<&str>,
    stop: &AtomicBool,
) -> AppResult<Option<u32>> {
    validate_app_selector_for_capture(selection)?;
    let matcher = SelectionMatcher::from_selection(selection);
    let mut refusals = Refusals::default();
    while !stop.load(Ordering::Relaxed) {
        if let Some(pid) = look_for_audio(deps, &matcher, render_device_id, &mut refusals)? {
            return Ok(Some(pid));
        }
        std::thread::sleep(POLL);
    }
    Ok(None)
}

/// One look at the processes that run now: an app that has closed has none,
/// and its PIDs may already be another program's.
fn look_for_audio(
    deps: &Deps<'_>,
    matcher: &SelectionMatcher<'_>,
    render_device_id: Option<&str>,
    refusals: &mut Refusals,
) -> AppResult<Option<u32>> {
    let Some(probe) = deps.process_loopback else {
        let snapshot = deps.processes.audio_snapshot(render_device_id)?;
        if snapshot.playing.is_empty() {
            return Ok(None);
        }
        let candidates = matcher.collect_candidate_pids(&snapshot.processes);
        let tree = ProcessTree::new(&snapshot.processes);
        return Ok(snapshot
            .playing
            .into_iter()
            .find_map(|pid| selected_ancestor(pid, &candidates, &tree)));
    };
    let processes = deps.processes.list_processes()?;
    let candidates = refusals.without_refused(matcher.collect_candidate_pids(&processes));
    if candidates.is_empty() {
        return Ok(None);
    }
    let tree = ProcessTree::new(&processes);
    let Some(pid) = playing_process(probe, &tree, &candidates, render_device_id)? else {
        return Ok(None);
    };
    let Err(error) = probe.probe_activation(pid) else {
        return Ok(Some(pid));
    };
    DEBUG_LOG.event(
        "debug",
        COMPONENT,
        "activation_probe_failed",
        &[("pid", &pid.to_string()), ("error", &error.to_string())],
    );
    refusals.add(pid, Instant::now());
    if refusals.give_up(Instant::now()) {
        return Err(AppError::infrastructure(
            "per-app capture",
            "audio was detected but Windows refused process-loopback activation for the matching process. Try selecting a different window/app, or enable 'only apps with active audio'.",
        ));
    }
    Ok(None)
}

/// The candidate that plays now, itself or through a process under it.
fn playing_process(
    probe: &dyn ProcessLoopbackPort,
    tree: &ProcessTree<'_>,
    candidates: &[u32],
    render_device_id: Option<&str>,
) -> AppResult<Option<u32>> {
    let metered = tree.with_descendants(candidates);
    let Some((peak_pid, peak)) = probe
        .best_session_peak_pid(render_device_id, &metered)?
        .filter(|(_, peak)| *peak >= PEAK_THRESHOLD)
    else {
        return Ok(None);
    };
    let capture_pid = selected_ancestor(peak_pid, candidates, tree);
    if let Some(capture_pid) = capture_pid {
        DEBUG_LOG.event(
            "debug",
            COMPONENT,
            "candidate_pid_selected",
            &[
                ("peak_pid", &peak_pid.to_string()),
                ("capture_pid", &capture_pid.to_string()),
                ("peak", &format!("{peak:.6}")),
            ],
        );
    }
    Ok(capture_pid)
}

/// The processes Windows refused to capture while they played.
#[derive(Default)]
struct Refusals {
    /// Left out until every candidate has been refused.
    pids: HashSet<u32>,
    count: u32,
    first: Option<Instant>,
}

impl Refusals {
    /// Refusals, and the time since the first, after which the wait is over.
    const MAX: u32 = 5;
    const PATIENCE: Duration = Duration::from_secs(10);

    /// The candidates not refused yet. With none left, the next look tries
    /// them all again.
    fn without_refused(&mut self, mut candidates: Vec<u32>) -> Vec<u32> {
        candidates.retain(|pid| !self.pids.contains(pid));
        if candidates.is_empty() {
            self.pids.clear();
        }
        candidates
    }

    fn add(&mut self, pid: u32, now: Instant) {
        self.pids.insert(pid);
        self.count = self.count.saturating_add(1);
        self.first.get_or_insert(now);
    }

    fn give_up(&self, now: Instant) -> bool {
        self.count >= Self::MAX
            && self
                .first
                .is_some_and(|first| now.duration_since(first) >= Self::PATIENCE)
    }
}

/// The highest selected process above the one that plays, whose loopback
/// takes in all of its tree.
fn selected_ancestor(pid: u32, selected_roots: &[u32], tree: &ProcessTree<'_>) -> Option<u32> {
    tree.lineage(pid)
        .into_iter()
        .rfind(|pid| selected_roots.contains(pid))
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    use super::*;
    use crate::recording::application::ports::{
        ProcessAudioSnapshot, ProcessLoopbackPort, ProcessesPort,
    };
    use crate::recording::domain::ProcessInfo;

    /// What the system shows at one look: its processes, and who plays.
    type Look = (Vec<ProcessInfo>, Vec<u32>);

    /// A system that changes at each look, and stops the wait at the last.
    struct System {
        looks: Mutex<VecDeque<Look>>,
        playing: Mutex<Vec<u32>>,
        /// The processes Windows refuses to capture.
        refused: Vec<u32>,
        probed: Mutex<Vec<u32>>,
        stop: AtomicBool,
    }

    impl ProcessesPort for System {
        fn audio_snapshot(&self, _: Option<&str>) -> AppResult<ProcessAudioSnapshot> {
            let mut looks = self.looks.lock().unwrap();
            let (processes, playing) = looks.pop_front().expect("the wait has stopped");
            self.stop.store(looks.is_empty(), Ordering::Relaxed);
            *self.playing.lock().unwrap() = playing.clone();
            Ok(ProcessAudioSnapshot { processes, playing })
        }
    }

    impl ProcessLoopbackPort for System {
        fn best_session_peak_pid(
            &self,
            _: Option<&str>,
            candidates: &[u32],
        ) -> AppResult<Option<(u32, f32)>> {
            let playing = self.playing.lock().unwrap();
            Ok(playing
                .iter()
                .find(|pid| candidates.contains(pid))
                .map(|pid| (*pid, 0.5)))
        }

        fn probe_activation(&self, pid: u32) -> AppResult<()> {
            self.probed.lock().unwrap().push(pid);
            if self.refused.contains(&pid) {
                return Err(AppError::infrastructure("probe", "refused"));
            }
            Ok(())
        }
    }

    /// Waits for `player.exe`: the process found, and the ones probed.
    fn wait(looks: Vec<Look>, refused: &[u32]) -> (Option<u32>, Vec<u32>) {
        wait_with_probe(looks, Some(refused))
    }

    fn wait_with_probe(looks: Vec<Look>, refused: Option<&[u32]>) -> (Option<u32>, Vec<u32>) {
        let system = System {
            looks: Mutex::new(looks.into()),
            playing: Mutex::default(),
            refused: refused.unwrap_or_default().to_vec(),
            probed: Mutex::default(),
            stop: AtomicBool::new(false),
        };
        let deps = Deps {
            processes: &system,
            process_loopback: refused.map(|_| &system as &dyn ProcessLoopbackPort),
        };
        let player = AppSelector::ByName {
            name: "player.exe".into(),
        };
        let found = resolve_per_app_pid_wait_for_audio(&deps, &player, None, &system.stop);
        (found.unwrap(), system.probed.into_inner().unwrap())
    }

    fn named(pid: u32, name: &str) -> ProcessInfo {
        ProcessInfo {
            name: name.into(),
            ..proc(pid, 0)
        }
    }

    #[test]
    fn with_no_probe_only_an_active_stream_in_the_selected_tree_ends_the_wait() {
        let apps = || vec![named(10, "player.exe"), proc(11, 10), proc(20, 0)];
        let looks = vec![(apps(), vec![20]), (apps(), vec![20, 11])];
        assert_eq!(wait_with_probe(looks, None), (Some(10), vec![]));
        assert_eq!(
            wait_with_probe(vec![(apps(), vec![20])], None),
            (None, vec![])
        );
    }

    #[test]
    fn the_wait_ends_when_the_app_plays() {
        let player = || vec![named(10, "player.exe")];
        let looks = vec![
            (vec![], vec![]),
            (player(), vec![]),
            (player(), vec![10]),
            (player(), vec![10]),
        ];

        assert_eq!(wait(looks, &[]), (Some(10), vec![10]));
    }

    #[test]
    fn a_program_that_takes_the_pid_of_the_closed_app_is_not_captured() {
        let looks = vec![
            (vec![named(10, "player.exe")], vec![]),
            (vec![named(10, "game.exe")], vec![10]),
        ];

        assert_eq!(wait(looks, &[]), (None, vec![]));
    }

    #[test]
    fn a_refused_process_leaves_its_turn_to_the_others_then_is_tried_again() {
        let both = || vec![named(10, "player.exe"), named(20, "player.exe")];
        let looks = vec![
            (both(), vec![10, 20]),
            (both(), vec![10, 20]),
            (both(), vec![10, 20]),
            (both(), vec![10, 20]),
        ];

        assert_eq!(wait(looks, &[10, 20]), (None, vec![10, 20, 10]));
    }

    #[test]
    fn the_wait_gives_up_after_enough_refusals_and_enough_time() {
        let start = Instant::now();
        let mut refusals = Refusals::default();
        assert!(!refusals.give_up(start + Refusals::PATIENCE));

        for _ in 1..Refusals::MAX {
            refusals.add(10, start);
        }
        assert!(
            !refusals.give_up(start + Refusals::PATIENCE),
            "too few refusals"
        );
        refusals.add(20, start + Duration::from_secs(1));
        assert!(
            !refusals.give_up(start + Duration::from_secs(9)),
            "too soon"
        );
        assert!(refusals.give_up(start + Refusals::PATIENCE));
    }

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

        assert_eq!(selected_ancestor(130, &[100], &tree), Some(100));
    }

    #[test]
    fn returns_none_when_peak_is_not_under_selected_roots() {
        let processes = [proc(10, 0), proc(11, 10), proc(50, 0), proc(60, 50)];
        let tree = ProcessTree::new(&processes);

        assert_eq!(selected_ancestor(60, &[11], &tree), None);
    }

    #[test]
    fn prefers_highest_selected_ancestor_for_capture_scope() {
        let processes = [proc(100, 0), proc(110, 100), proc(120, 110), proc(130, 120)];
        let tree = ProcessTree::new(&processes);

        assert_eq!(selected_ancestor(120, &[110, 120], &tree), Some(110));
    }
}
