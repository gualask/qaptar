use std::time::{Duration, Instant};

use super::sync_controller::{AutoTuneStats, MicQueueTimeline, SyncController, SyncWindowStats};

const COMPONENT: &str = "wasapi";

/// Windowed diagnostics counters for mic/render mixing.
pub(super) struct MixDiagnostics {
    pub(super) dropped_samples: usize,
    pub(super) underflow_samples: usize,
    pub(super) concealed_samples: usize,
    pub(super) queue_high_water_samples: usize,
    pub(super) render_samples: usize,
    pub(super) render_non_silent_samples: usize,
    pub(super) render_peak_abs_max: f32,
    pub(super) mic_pushed_samples: usize,
    pub(super) sync_late_drop_samples: usize,
    pub(super) sync_gap_samples: usize,
    pub(super) sync_jitter_absorbed_samples: usize,
    interval: Duration,
    last_log: Instant,
}

impl MixDiagnostics {
    /// Creates a diagnostics accumulator with fixed emit interval.
    pub(super) fn new(interval: Duration) -> Self {
        Self {
            dropped_samples: 0,
            underflow_samples: 0,
            concealed_samples: 0,
            queue_high_water_samples: 0,
            render_samples: 0,
            render_non_silent_samples: 0,
            render_peak_abs_max: 0.0,
            mic_pushed_samples: 0,
            sync_late_drop_samples: 0,
            sync_gap_samples: 0,
            sync_jitter_absorbed_samples: 0,
            interval,
            last_log: Instant::now(),
        }
    }

    /// Emits periodic sync and mix diagnostics, then resets window counters.
    pub(super) fn maybe_emit(
        &mut self,
        sync_controller: &mut SyncController,
        mic_timeline: &mut MicQueueTimeline,
        mic_gate_mix_gain: f32,
    ) {
        if self.last_log.elapsed() < self.interval {
            return;
        }

        let queue_now_samples = mic_timeline.available();
        // Feed one diagnostics window into adaptive sync logic.
        let autotune = sync_controller.observe_window(
            SyncWindowStats {
                render_samples: self.render_samples,
                queue_now_samples,
                gap_samples: self.sync_gap_samples,
                late_drop_samples: self.sync_late_drop_samples,
            },
            mic_timeline,
        );
        self.emit_autotune_event_if_needed(autotune);

        if self.has_mix_diagnostics_activity() {
            // Emit only when meaningful activity/anomaly happened in the window.
            self.emit_mix_diagnostics_event(queue_now_samples, mic_gate_mix_gain, autotune);
        }

        self.reset(mic_timeline.available());
    }

    /// Emits sync autotune event only when tuning values changed this window.
    fn emit_autotune_event_if_needed(&self, autotune: AutoTuneStats) {
        if autotune.offset_correction_samples == 0
            && autotune.jitter_tolerance_up_samples == 0
            && autotune.jitter_tolerance_down_samples == 0
        {
            return;
        }
        let correction_s = autotune.offset_correction_samples.to_string();
        let tol_s = autotune.jitter_tolerance_samples.to_string();
        let target_s = autotune.target_queue_samples.to_string();
        let offset_s = autotune.offset_samples.to_string();
        let up_s = autotune.jitter_tolerance_up_samples.to_string();
        let down_s = autotune.jitter_tolerance_down_samples.to_string();
        crate::shared::kernel::diagnostic::debug_log::event(
            "debug",
            COMPONENT,
            "mic_sync_autotune",
            &[
                ("offset_correction_samples", correction_s.as_str()),
                ("jitter_tolerance_samples", tol_s.as_str()),
                ("target_queue_samples", target_s.as_str()),
                ("offset_samples", offset_s.as_str()),
                ("jitter_tolerance_up_samples", up_s.as_str()),
                ("jitter_tolerance_down_samples", down_s.as_str()),
            ],
        );
    }

    /// Returns true when this window contains meaningful mix/sync activity.
    fn has_mix_diagnostics_activity(&self) -> bool {
        self.dropped_samples > 0
            || self.underflow_samples > 0
            || self.queue_high_water_samples > 0
            || self.sync_late_drop_samples > 0
            || self.sync_gap_samples > 0
    }

    /// Emits aggregate mix/sync diagnostics for the current window.
    fn emit_mix_diagnostics_event(
        &self,
        queue_now_samples: usize,
        mic_gate_mix_gain: f32,
        autotune: AutoTuneStats,
    ) {
        let dropped_s = self.dropped_samples.to_string();
        let underflow_s = self.underflow_samples.to_string();
        let concealed_s = self.concealed_samples.to_string();
        let highwater_s = self.queue_high_water_samples.to_string();
        let queue_now_s = queue_now_samples.to_string();
        let mix_gate_s = format!("{mic_gate_mix_gain:.4}");
        let render_s = self.render_samples.to_string();
        let render_non_silent_s = self.render_non_silent_samples.to_string();
        let render_peak_s = format!("{:.6}", self.render_peak_abs_max);
        let mic_pushed_s = self.mic_pushed_samples.to_string();
        let sync_late_drop_s = self.sync_late_drop_samples.to_string();
        let sync_gap_s = self.sync_gap_samples.to_string();
        let sync_jitter_absorbed_s = self.sync_jitter_absorbed_samples.to_string();
        let sync_offset_s = autotune.offset_samples.to_string();
        let sync_jitter_tolerance_s = autotune.jitter_tolerance_samples.to_string();
        let sync_target_queue_s = autotune.target_queue_samples.to_string();
        crate::shared::kernel::diagnostic::debug_log::event(
            "debug",
            COMPONENT,
            "mic_mix_diagnostics",
            &[
                ("dropped_samples", dropped_s.as_str()),
                ("underflow_samples", underflow_s.as_str()),
                ("concealed_samples", concealed_s.as_str()),
                ("queue_high_water_samples", highwater_s.as_str()),
                ("queue_now_samples", queue_now_s.as_str()),
                ("mix_gate_gain", mix_gate_s.as_str()),
                ("render_samples", render_s.as_str()),
                ("render_non_silent_samples", render_non_silent_s.as_str()),
                ("render_peak_abs_max", render_peak_s.as_str()),
                ("mic_pushed_samples", mic_pushed_s.as_str()),
                ("sync_late_drop_samples", sync_late_drop_s.as_str()),
                ("sync_gap_samples", sync_gap_s.as_str()),
                (
                    "sync_jitter_absorbed_samples",
                    sync_jitter_absorbed_s.as_str(),
                ),
                (
                    "sync_jitter_tolerance_samples",
                    sync_jitter_tolerance_s.as_str(),
                ),
                ("sync_target_queue_samples", sync_target_queue_s.as_str()),
                ("sync_offset_samples", sync_offset_s.as_str()),
            ],
        );
    }

    /// Resets all window counters after an emission cycle.
    fn reset(&mut self, queue_now_samples: usize) {
        self.dropped_samples = 0;
        self.underflow_samples = 0;
        self.concealed_samples = 0;
        self.queue_high_water_samples = queue_now_samples;
        self.render_samples = 0;
        self.render_non_silent_samples = 0;
        self.render_peak_abs_max = 0.0;
        self.mic_pushed_samples = 0;
        self.sync_late_drop_samples = 0;
        self.sync_gap_samples = 0;
        self.sync_jitter_absorbed_samples = 0;
        self.last_log = Instant::now();
    }
}
