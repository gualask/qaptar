use std::time::{Duration, Instant};

use crate::recording::domain::MicMode;
use crate::recording::infrastructure::windows::com::STUCK_CALL_TIMEOUT;

use super::mic_activity::{MicActivity, MicCheck};
use super::sync_controller::MicQueueTimeline;

const COMPONENT: &str = "wasapi";

pub(super) struct MicGateRuntime {
    /// Missing when the mode alone decides.
    activity: Option<MicActivity>,
    last_check: Instant,
    open: bool,
    last_matched_pid: Option<u32>,
}

/// Whether the mic may be mixed, and why.
struct Decision {
    open: bool,
    reason: &'static str,
    error: Option<String>,
}

impl Decision {
    fn new(open: bool, reason: &'static str) -> Self {
        Self {
            open,
            reason,
            error: None,
        }
    }
}

/// Only a check that finds no app on the mic closes the gate: one that failed,
/// or did not come for `waited`, must not cost the user's voice. `None` while
/// the next check is awaited.
fn decide(check: Option<MicCheck>, waited: Duration) -> Option<Decision> {
    match check {
        Some(Ok(Some(_))) => Some(Decision::new(true, "activity_detected")),
        Some(Ok(None)) => Some(Decision::new(false, "no_active_capture_sessions")),
        Some(Err(error)) => Some(Decision {
            error: Some(error),
            ..Decision::new(true, "check_failed")
        }),
        None if waited >= STUCK_CALL_TIMEOUT => Some(Decision::new(true, "check_timed_out")),
        None => None,
    }
}

impl MicGateRuntime {
    pub(super) fn new(mode: MicMode, pids: Option<&[u32]>) -> Self {
        let activity = match (mode, pids) {
            (MicMode::Auto, Some(pids)) if !pids.is_empty() => Some(MicActivity::start(pids)),
            _ => None,
        };
        // Do not mix unrelated mic audio while the first check is pending.
        Self {
            open: activity.is_none() && mode != MicMode::Off,
            activity,
            last_check: Instant::now(),
            last_matched_pid: None,
        }
    }

    /// Follows the checks completed so far; returns whether the mic may be mixed.
    pub(super) fn update(
        &mut self,
        mic_timeline: &mut MicQueueTimeline,
        mic_gate_mix_gain: f32,
    ) -> bool {
        let Some(activity) = &self.activity else {
            return self.open;
        };
        let check = activity.latest();
        if check.is_some() {
            self.last_check = Instant::now();
        }
        if let Some(Ok(Some(pid))) = check {
            self.last_matched_pid = Some(pid);
        }
        if let Some(decision) = decide(check, self.last_check.elapsed())
            && decision.open != self.open
        {
            self.switch(&decision, mic_timeline, mic_gate_mix_gain);
        }
        self.open
    }

    fn switch(
        &mut self,
        decision: &Decision,
        mic_timeline: &mut MicQueueTimeline,
        mic_gate_mix_gain: f32,
    ) {
        log_mic_gate_state_changed(
            decision,
            self.last_matched_pid,
            mic_timeline.available(),
            mic_gate_mix_gain,
        );
        if !decision.open {
            // Drop queued mic samples when gate closes to avoid stale carry-over.
            mic_timeline.clear();
            self.last_matched_pid = None;
        }
        self.open = decision.open;
    }
}

/// Emits gate state transition diagnostics.
fn log_mic_gate_state_changed(
    decision: &Decision,
    last_mic_matched_pid: Option<u32>,
    queue_samples: usize,
    mix_gate_gain: f32,
) {
    let (from_s, to_s) = if decision.open {
        ("closed", "open")
    } else {
        ("open", "closed")
    };
    let queue_s = queue_samples.to_string();
    let mix_gate_s = format!("{mix_gate_gain:.4}");
    let matched_pid_s = last_mic_matched_pid
        .map(|p| p.to_string())
        .unwrap_or_else(|| "<none>".to_string());
    crate::recording::application::DEBUG_LOG.event(
        "debug",
        COMPONENT,
        "mic_gate_state_changed",
        &[
            ("from", from_s),
            ("to", to_s),
            ("reason", decision.reason),
            ("error", decision.error.as_deref().unwrap_or("<none>")),
            ("matched_pid", matched_pid_s.as_str()),
            ("queue_samples", queue_s.as_str()),
            ("mix_gate_gain", mix_gate_s.as_str()),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_check_that_finds_no_app_on_the_mic_closes_the_gate() {
        let decided = |check, waited| decide(check, waited).map(|d| (d.open, d.reason));

        assert_eq!(
            decided(Some(Ok(Some(42))), Duration::ZERO),
            Some((true, "activity_detected"))
        );
        assert_eq!(
            decided(Some(Ok(None)), Duration::ZERO),
            Some((false, "no_active_capture_sessions"))
        );
        assert_eq!(
            decided(Some(Err("session error".into())), Duration::ZERO),
            Some((true, "check_failed"))
        );
        assert_eq!(
            decided(None, STUCK_CALL_TIMEOUT),
            Some((true, "check_timed_out"))
        );
        assert_eq!(decided(None, Duration::ZERO), None);
    }

    #[test]
    fn a_stuck_check_opens_the_mic_until_checks_come_back() {
        let (activity, latest) = MicActivity::without_worker();
        let mut gate = MicGateRuntime {
            activity: Some(activity),
            last_check: Instant::now(),
            open: false,
            last_matched_pid: None,
        };
        let mut timeline = MicQueueTimeline::new(8);
        assert!(!gate.update(&mut timeline, 0.0));

        gate.last_check = Instant::now().checked_sub(STUCK_CALL_TIMEOUT).unwrap();
        assert!(gate.update(&mut timeline, 0.0));

        *latest.lock().unwrap() = Some(Ok(None));
        assert!(!gate.update(&mut timeline, 0.0));
        assert!(!gate.update(&mut timeline, 0.0));
    }
}
