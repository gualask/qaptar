use std::time::Duration;

use crate::domain::dsp::SampleQueue;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct PacketSyncStats {
    pub(super) dropped_samples: usize,
    pub(super) gap_samples: usize,
    pub(super) jitter_absorbed_samples: usize,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct AlignSyncStats {
    pub(super) late_drop_samples: usize,
    pub(super) leading_missing_samples: usize,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct AutoTuneStats {
    pub(super) jitter_tolerance_samples: usize,
    pub(super) target_queue_samples: usize,
    pub(super) offset_samples: i64,
    pub(super) offset_correction_samples: i64,
    pub(super) jitter_tolerance_up_samples: usize,
    pub(super) jitter_tolerance_down_samples: usize,
}

pub(super) struct SyncController {
    channels: usize,
    offset_samples: Option<i64>,
    jitter_tolerance_samples: usize,
    jitter_tolerance_min_samples: usize,
    jitter_tolerance_max_samples: usize,
    jitter_tolerance_step_samples: usize,
    gap_bad_windows: u32,
    gap_clean_windows: u32,
    target_queue_samples: Option<usize>,
    target_queue_ema_samples: Option<f32>,
    drift_deadband_samples: usize,
    drift_outside_band_windows: u32,
    max_offset_step_samples: usize,
}

impl SyncController {
    pub(super) fn new(sample_rate_hz: u32, channels: usize, diag_interval: Duration) -> Self {
        let base_ms = |ms: u32| samples_for_ms(sample_rate_hz, channels, ms);
        let diag_seconds = diag_interval.as_secs_f32().max(0.5);
        let max_offset_step_ms_per_sec = 2.0f32;
        let max_offset_step_samples =
            ((base_ms(1) as f32) * max_offset_step_ms_per_sec * diag_seconds).round() as usize;

        Self {
            channels: channels.max(1),
            offset_samples: None,
            jitter_tolerance_samples: base_ms(20),
            jitter_tolerance_min_samples: base_ms(10),
            jitter_tolerance_max_samples: base_ms(40),
            jitter_tolerance_step_samples: base_ms(2),
            gap_bad_windows: 0,
            gap_clean_windows: 0,
            target_queue_samples: None,
            target_queue_ema_samples: None,
            drift_deadband_samples: base_ms(5),
            drift_outside_band_windows: 0,
            max_offset_step_samples: max_offset_step_samples.max(channels.max(1)),
        }
    }

    pub(super) fn establish_offset_from_mic(
        &mut self,
        last_render_sample_index: Option<i64>,
        raw_mic_packet_index: i64,
        mic_queue_start_sample: &mut Option<i64>,
    ) -> Option<i64> {
        if self.offset_samples.is_some() {
            return None;
        }
        let render_index = last_render_sample_index?;
        let offset = render_index.saturating_sub(raw_mic_packet_index);
        self.offset_samples = Some(offset);
        if let Some(start) = *mic_queue_start_sample {
            *mic_queue_start_sample = Some(start.saturating_add(offset));
        }
        Some(offset)
    }

    pub(super) fn establish_offset_from_render(
        &mut self,
        render_sample_index: i64,
        mic_queue_start_sample: &mut Option<i64>,
    ) -> Option<i64> {
        if self.offset_samples.is_some() {
            return None;
        }
        let start = (*mic_queue_start_sample)?;
        let offset = render_sample_index.saturating_sub(start);
        self.offset_samples = Some(offset);
        *mic_queue_start_sample = Some(start.saturating_add(offset));
        Some(offset)
    }

    pub(super) fn apply_offset(&self, raw_sample_index: i64) -> i64 {
        raw_sample_index.saturating_add(self.offset_samples.unwrap_or(0))
    }

    pub(super) fn push_timed_packet(
        &mut self,
        mic_queue: &mut SampleQueue,
        mic_queue_start_sample: &mut Option<i64>,
        packet_sample_index: i64,
        packet_samples: &[f32],
        scratch: &mut Vec<f32>,
    ) -> PacketSyncStats {
        if packet_samples.is_empty() {
            return PacketSyncStats::default();
        }

        let mut stats = PacketSyncStats::default();
        let mut packet_index = packet_sample_index;
        let mut push_slice: &[f32] = packet_samples;

        if let Some(start) = *mic_queue_start_sample {
            let queue_end = start.saturating_add(mic_queue.available() as i64);
            let timing_error = packet_index.saturating_sub(queue_end);
            let timing_error_abs = timing_error.unsigned_abs() as usize;
            if timing_error_abs > 0 && timing_error_abs <= self.jitter_tolerance_samples {
                packet_index = queue_end;
                stats.jitter_absorbed_samples = stats
                    .jitter_absorbed_samples
                    .saturating_add(timing_error_abs);
            }

            if packet_index > queue_end {
                let gap = (packet_index - queue_end) as usize;
                if gap > 0 {
                    scratch.clear();
                    scratch.resize(gap, 0.0);
                    let dropped = mic_queue.push_slice(scratch);
                    if dropped > 0 {
                        *mic_queue_start_sample = Some(start.saturating_add(dropped as i64));
                        stats.dropped_samples = stats.dropped_samples.saturating_add(dropped);
                    }
                    stats.gap_samples = stats.gap_samples.saturating_add(gap);
                }
            } else if packet_index < queue_end {
                let overlap = (queue_end - packet_index) as usize;
                if overlap >= packet_samples.len() {
                    return stats;
                }
                push_slice = &packet_samples[overlap..];
            }
        } else {
            *mic_queue_start_sample = Some(packet_index);
        }

        if push_slice.is_empty() {
            return stats;
        }

        let dropped = mic_queue.push_slice(push_slice);
        if dropped > 0 {
            let start = mic_queue_start_sample.unwrap_or(packet_index);
            *mic_queue_start_sample = Some(start.saturating_add(dropped as i64));
            stats.dropped_samples = stats.dropped_samples.saturating_add(dropped);
        }

        stats
    }

    pub(super) fn align_queue_to_render(
        &mut self,
        mic_queue: &mut SampleQueue,
        mic_queue_start_sample: &mut Option<i64>,
        render_sample_index: i64,
        scratch: &mut Vec<f32>,
    ) -> AlignSyncStats {
        let Some(start) = *mic_queue_start_sample else {
            return AlignSyncStats::default();
        };

        if render_sample_index < start {
            return AlignSyncStats {
                leading_missing_samples: (start - render_sample_index) as usize,
                ..AlignSyncStats::default()
            };
        }

        if render_sample_index == start {
            return AlignSyncStats::default();
        }

        let delta = (render_sample_index - start) as usize;
        let available = mic_queue.available();
        let to_drop = delta.min(available);
        if to_drop > 0 {
            drop_prefix_samples(mic_queue, to_drop, scratch);
            *mic_queue_start_sample = Some(start.saturating_add(to_drop as i64));
        }

        AlignSyncStats {
            late_drop_samples: to_drop,
            leading_missing_samples: delta.saturating_sub(to_drop),
        }
    }

    pub(super) fn observe_window(
        &mut self,
        render_samples: usize,
        queue_now_samples: usize,
        gap_samples: usize,
        late_drop_samples: usize,
        mic_queue_start_sample: &mut Option<i64>,
    ) -> AutoTuneStats {
        if queue_now_samples > 0 {
            let queue_now = queue_now_samples as f32;
            self.target_queue_ema_samples = Some(match self.target_queue_ema_samples {
                Some(prev) => (prev * 0.9) + (queue_now * 0.1),
                None => queue_now,
            });
            if let Some(ema) = self.target_queue_ema_samples {
                self.target_queue_samples = Some((ema.round() as usize).max(self.channels));
            }
        }

        let mut stats = AutoTuneStats::default();
        let bad_gap = late_drop_samples > 0
            || (render_samples > 0 && (gap_samples as f32 / render_samples as f32) > 0.0015f32);
        if bad_gap {
            self.gap_bad_windows = self.gap_bad_windows.saturating_add(1);
            self.gap_clean_windows = 0;
        } else if render_samples > 0 && gap_samples == 0 && late_drop_samples == 0 {
            self.gap_clean_windows = self.gap_clean_windows.saturating_add(1);
            self.gap_bad_windows = 0;
        } else {
            self.gap_bad_windows = 0;
            self.gap_clean_windows = 0;
        }

        if self.gap_bad_windows >= 2
            && self.jitter_tolerance_samples < self.jitter_tolerance_max_samples
        {
            let next = self
                .jitter_tolerance_samples
                .saturating_add(self.jitter_tolerance_step_samples)
                .min(self.jitter_tolerance_max_samples);
            stats.jitter_tolerance_up_samples = next.saturating_sub(self.jitter_tolerance_samples);
            self.jitter_tolerance_samples = next;
            self.gap_bad_windows = 0;
        }

        if self.gap_clean_windows >= 6
            && self.jitter_tolerance_samples > self.jitter_tolerance_min_samples
        {
            let next = self
                .jitter_tolerance_samples
                .saturating_sub(self.jitter_tolerance_step_samples)
                .max(self.jitter_tolerance_min_samples);
            stats.jitter_tolerance_down_samples =
                self.jitter_tolerance_samples.saturating_sub(next);
            self.jitter_tolerance_samples = next;
            self.gap_clean_windows = 0;
        }

        if let Some(target) = self.target_queue_samples {
            // Offset drift correction needs active render packets as timeline anchor.
            // Without render reference we only keep queue stats but avoid retuning offsets.
            if render_samples == 0 {
                self.drift_outside_band_windows = 0;
            } else {
                let queue_error = queue_now_samples as i64 - target as i64;
                if (queue_error.unsigned_abs() as usize) > self.drift_deadband_samples {
                    self.drift_outside_band_windows =
                        self.drift_outside_band_windows.saturating_add(1);
                } else {
                    self.drift_outside_band_windows = 0;
                }

                if self.drift_outside_band_windows >= 3 {
                    let abs_error = queue_error.unsigned_abs() as usize;
                    let correction_step = (abs_error / 4)
                        .max(self.channels)
                        .min(self.max_offset_step_samples);
                    // queue_error > 0 means queue is too large, so shift mic timeline earlier
                    // to let aligner consume more mic samples.
                    let correction = if queue_error > 0 {
                        -(correction_step as i64)
                    } else {
                        correction_step as i64
                    };
                    if let Some(offset) = self.offset_samples {
                        let updated = offset.saturating_add(correction);
                        self.offset_samples = Some(updated);
                        if let Some(start) = *mic_queue_start_sample {
                            *mic_queue_start_sample = Some(start.saturating_add(correction));
                        }
                        stats.offset_correction_samples = correction;
                    }
                    self.drift_outside_band_windows = 0;
                }
            }
        }

        stats.jitter_tolerance_samples = self.jitter_tolerance_samples;
        stats.target_queue_samples = self.target_queue_samples.unwrap_or(0);
        stats.offset_samples = self.offset_samples.unwrap_or(0);
        stats
    }
}

fn samples_for_ms(sample_rate_hz: u32, channels: usize, ms: u32) -> usize {
    ((sample_rate_hz as usize * channels.max(1) * ms as usize) / 1000).max(channels.max(1))
}

fn drop_prefix_samples(queue: &mut SampleQueue, samples: usize, scratch: &mut Vec<f32>) {
    if samples == 0 {
        return;
    }
    scratch.clear();
    scratch.resize(samples, 0.0);
    let _ = queue.pop_prefix_into(scratch);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_packet_absorbs_small_jitter_without_gap() {
        let mut ctrl = SyncController::new(48_000, 2, Duration::from_secs(2));
        let mut q = SampleQueue::new(100_000);
        let mut q_start = None;
        let mut scratch = Vec::new();
        let packet = vec![0.25f32; 960];

        let first = ctrl.push_timed_packet(&mut q, &mut q_start, 0, &packet, &mut scratch);
        assert_eq!(first.gap_samples, 0);
        assert_eq!(first.jitter_absorbed_samples, 0);
        assert_eq!(q.available(), 960);

        let second = ctrl.push_timed_packet(&mut q, &mut q_start, 970, &packet, &mut scratch);
        assert_eq!(second.gap_samples, 0);
        assert_eq!(second.jitter_absorbed_samples, 10);
        assert_eq!(q.available(), 1_920);
    }

    #[test]
    fn observe_window_increases_tolerance_after_persistent_gaps() {
        let mut ctrl = SyncController::new(48_000, 2, Duration::from_secs(2));
        let mut q_start = Some(0i64);

        let base = ctrl
            .observe_window(192_000, 5_000, 0, 0, &mut q_start)
            .jitter_tolerance_samples;
        let _ = ctrl.observe_window(192_000, 5_000, 2_000, 0, &mut q_start);
        let tuned = ctrl.observe_window(192_000, 5_000, 2_000, 0, &mut q_start);
        assert!(tuned.jitter_tolerance_samples > base);
        assert!(tuned.jitter_tolerance_up_samples > 0);
    }

    #[test]
    fn observe_window_applies_slow_offset_correction_on_persistent_queue_error() {
        let mut ctrl = SyncController::new(48_000, 2, Duration::from_secs(2));
        let mut q_start = Some(5_000i64);
        let _ = ctrl.establish_offset_from_render(5_000, &mut q_start);

        let _ = ctrl.observe_window(192_000, 5_000, 0, 0, &mut q_start);
        let _ = ctrl.observe_window(192_000, 9_000, 0, 0, &mut q_start);
        let _ = ctrl.observe_window(192_000, 9_000, 0, 0, &mut q_start);
        let corrected = ctrl.observe_window(192_000, 9_000, 0, 0, &mut q_start);

        assert!(corrected.offset_correction_samples < 0);
    }

    #[test]
    fn observe_window_does_not_correct_offset_without_render_anchor() {
        let mut ctrl = SyncController::new(48_000, 2, Duration::from_secs(2));
        let mut q_start = Some(5_000i64);
        let _ = ctrl.establish_offset_from_render(5_000, &mut q_start);

        let _ = ctrl.observe_window(192_000, 5_000, 0, 0, &mut q_start);
        let a = ctrl.observe_window(0, 9_000, 0, 0, &mut q_start);
        let b = ctrl.observe_window(0, 9_000, 0, 0, &mut q_start);
        let c = ctrl.observe_window(0, 9_000, 0, 0, &mut q_start);

        assert_eq!(a.offset_correction_samples, 0);
        assert_eq!(b.offset_correction_samples, 0);
        assert_eq!(c.offset_correction_samples, 0);
    }
}
