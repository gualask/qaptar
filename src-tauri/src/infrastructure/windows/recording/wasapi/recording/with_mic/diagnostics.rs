use std::time::{Duration, Instant};

use crate::domain::dsp::SampleQueue;

use super::sync_controller::SyncController;

const COMPONENT: &str = "wasapi";

pub(super) struct MixDiagnostics {
    pub(super) dropped_samples: usize,
    pub(super) underflow_samples: usize,
    pub(super) concealed_samples: usize,
    pub(super) queue_high_water_samples: usize,
    pub(super) render_samples: usize,
    pub(super) mic_pushed_samples: usize,
    pub(super) sync_late_drop_samples: usize,
    pub(super) sync_gap_samples: usize,
    pub(super) sync_jitter_absorbed_samples: usize,
    interval: Duration,
    last_log: Instant,
}

impl MixDiagnostics {
    pub(super) fn new(interval: Duration) -> Self {
        Self {
            dropped_samples: 0,
            underflow_samples: 0,
            concealed_samples: 0,
            queue_high_water_samples: 0,
            render_samples: 0,
            mic_pushed_samples: 0,
            sync_late_drop_samples: 0,
            sync_gap_samples: 0,
            sync_jitter_absorbed_samples: 0,
            interval,
            last_log: Instant::now(),
        }
    }

    pub(super) fn maybe_emit(
        &mut self,
        sync_controller: &mut SyncController,
        mic_queue: &SampleQueue,
        mic_queue_start_sample: &mut Option<i64>,
        mic_gate_mix_gain: f32,
    ) {
        if self.last_log.elapsed() < self.interval {
            return;
        }

        let queue_now_samples = mic_queue.available();
        let autotune = sync_controller.observe_window(
            self.render_samples,
            queue_now_samples,
            self.sync_gap_samples,
            self.sync_late_drop_samples,
            mic_queue_start_sample,
        );
        if autotune.offset_correction_samples != 0
            || autotune.jitter_tolerance_up_samples > 0
            || autotune.jitter_tolerance_down_samples > 0
        {
            let correction_s = autotune.offset_correction_samples.to_string();
            let tol_s = autotune.jitter_tolerance_samples.to_string();
            let target_s = autotune.target_queue_samples.to_string();
            let offset_s = autotune.offset_samples.to_string();
            let up_s = autotune.jitter_tolerance_up_samples.to_string();
            let down_s = autotune.jitter_tolerance_down_samples.to_string();
            crate::shared::diagnostic::debug_log::event(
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

        if self.dropped_samples > 0
            || self.underflow_samples > 0
            || self.queue_high_water_samples > 0
            || self.sync_late_drop_samples > 0
            || self.sync_gap_samples > 0
        {
            let dropped_s = self.dropped_samples.to_string();
            let underflow_s = self.underflow_samples.to_string();
            let concealed_s = self.concealed_samples.to_string();
            let highwater_s = self.queue_high_water_samples.to_string();
            let queue_now_s = queue_now_samples.to_string();
            let mix_gate_s = format!("{mic_gate_mix_gain:.4}");
            let render_s = self.render_samples.to_string();
            let mic_pushed_s = self.mic_pushed_samples.to_string();
            let sync_late_drop_s = self.sync_late_drop_samples.to_string();
            let sync_gap_s = self.sync_gap_samples.to_string();
            let sync_jitter_absorbed_s = self.sync_jitter_absorbed_samples.to_string();
            let sync_offset_s = autotune.offset_samples.to_string();
            let sync_jitter_tolerance_s = autotune.jitter_tolerance_samples.to_string();
            let sync_target_queue_s = autotune.target_queue_samples.to_string();
            crate::shared::diagnostic::debug_log::event(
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

        self.reset(mic_queue.available());
    }

    fn reset(&mut self, queue_now_samples: usize) {
        self.dropped_samples = 0;
        self.underflow_samples = 0;
        self.concealed_samples = 0;
        self.queue_high_water_samples = queue_now_samples;
        self.render_samples = 0;
        self.mic_pushed_samples = 0;
        self.sync_late_drop_samples = 0;
        self.sync_gap_samples = 0;
        self.sync_jitter_absorbed_samples = 0;
        self.last_log = Instant::now();
    }
}
