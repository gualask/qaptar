use std::time::{Duration, Instant};

use crate::domain::dsp::SampleQueue;
use crate::domain::MicMode;

use super::mic_input;

const COMPONENT: &str = "wasapi";

pub(super) struct MicGateRuntime {
    interval: Duration,
    gate_state: bool,
    last_gate_check: Instant,
    last_allowed: bool,
    last_matched_pid: Option<u32>,
}

impl MicGateRuntime {
    pub(super) fn new(mic_enabled: bool, interval: Duration) -> Self {
        Self {
            interval,
            gate_state: true,
            last_gate_check: Instant::now()
                .checked_sub(interval)
                .unwrap_or_else(Instant::now),
            last_allowed: mic_enabled,
            last_matched_pid: None,
        }
    }

    pub(super) fn update(
        &mut self,
        mic_mode: MicMode,
        mic_gate_pids: Option<&[u32]>,
        mic_queue: &mut SampleQueue,
        mic_queue_start_sample: &mut Option<i64>,
        mic_gate_mix_gain: f32,
    ) -> bool {
        let (mic_allowed, mic_matched_pid) = mic_input::mic_allowed(
            mic_mode,
            mic_gate_pids,
            &mut self.gate_state,
            &mut self.last_gate_check,
            self.interval,
        );
        if let Some(matched_pid) = mic_matched_pid {
            self.last_matched_pid = Some(matched_pid);
        }
        if mic_allowed != self.last_allowed {
            log_mic_gate_state_changed(
                self.last_allowed,
                mic_allowed,
                mic_matched_pid,
                self.last_matched_pid,
                mic_queue.available(),
                mic_gate_mix_gain,
            );
            if !mic_allowed {
                mic_queue.clear();
                *mic_queue_start_sample = None;
                self.last_matched_pid = None;
            }
            self.last_allowed = mic_allowed;
        }
        mic_allowed
    }
}

fn log_mic_gate_state_changed(
    was_open: bool,
    now_open: bool,
    mic_matched_pid: Option<u32>,
    last_mic_matched_pid: Option<u32>,
    queue_samples: usize,
    mix_gate_gain: f32,
) {
    let from_s = if was_open { "open" } else { "closed" };
    let to_s = if now_open { "open" } else { "closed" };
    let reason_s = if now_open {
        if mic_matched_pid.is_some() {
            "activity_detected"
        } else {
            "probe_fail_open_or_no_filter"
        }
    } else {
        "no_active_capture_sessions"
    };
    let queue_s = queue_samples.to_string();
    let mix_gate_s = format!("{mix_gate_gain:.4}");
    let matched_pid_s = last_mic_matched_pid
        .map(|p| p.to_string())
        .unwrap_or_else(|| "<none>".to_string());
    crate::shared::diagnostic::debug_log::event(
        "debug",
        COMPONENT,
        "mic_gate_state_changed",
        &[
            ("from", from_s),
            ("to", to_s),
            ("reason", reason_s),
            ("matched_pid", matched_pid_s.as_str()),
            ("queue_samples", queue_s.as_str()),
            ("mix_gate_gain", mix_gate_s.as_str()),
        ],
    );
}
