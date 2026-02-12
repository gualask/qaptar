use std::time::Duration;

use super::{AlignSyncStats, AutoTuneStats, MicQueueTimeline, PacketSyncStats, SyncWindowStats};

/// Maintains mic/render timeline synchronization and adaptive tuning state.
pub(in super::super) struct SyncController {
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
    /// Creates a new sync controller with thresholds derived from sample rate.
    pub(in super::super) fn new(
        sample_rate_hz: u32,
        channels: usize,
        diag_interval: Duration,
    ) -> Self {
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

    /// Establishes initial mic->render offset from first timed mic packet.
    ///
    /// Returns the established offset once, then returns `None` on subsequent calls.
    pub(in super::super) fn establish_offset_from_mic(
        &mut self,
        last_render_sample_index: Option<i64>,
        raw_mic_packet_index: i64,
        timeline: &mut MicQueueTimeline,
    ) -> Option<i64> {
        if self.offset_samples.is_some() {
            return None;
        }
        let render_index = last_render_sample_index?;
        let offset = render_index.saturating_sub(raw_mic_packet_index);
        self.offset_samples = Some(offset);
        timeline.shift_start_by_samples(offset);
        Some(offset)
    }

    /// Establishes initial offset using current render index and queued mic anchor.
    ///
    /// Returns the established offset once, then returns `None` on subsequent calls.
    pub(in super::super) fn establish_offset_from_render(
        &mut self,
        render_sample_index: i64,
        timeline: &mut MicQueueTimeline,
    ) -> Option<i64> {
        if self.offset_samples.is_some() {
            return None;
        }
        let start = timeline.start_sample()?;
        let offset = render_sample_index.saturating_sub(start);
        self.offset_samples = Some(offset);
        timeline.set_start_sample(Some(start.saturating_add(offset)));
        Some(offset)
    }

    /// Applies the current offset to a raw sample index.
    pub(in super::super) fn apply_offset(&self, raw_sample_index: i64) -> i64 {
        raw_sample_index.saturating_add(self.offset_samples.unwrap_or(0))
    }

    /// Inserts one mic packet into the timeline queue with jitter/gap handling.
    pub(in super::super) fn push_timed_packet(
        &mut self,
        timeline: &mut MicQueueTimeline,
        packet_sample_index: i64,
        packet_samples: &[f32],
    ) -> PacketSyncStats {
        if packet_samples.is_empty() {
            return PacketSyncStats::default();
        }

        let mut stats = PacketSyncStats::default();
        let mut packet_index = packet_sample_index;
        // Align incoming packet against current queue timeline before enqueue.
        let trim_front = if timeline.start_sample().is_some() {
            match self.reconcile_packet_timing(
                timeline,
                &mut packet_index,
                packet_samples.len(),
                &mut stats,
            ) {
                Some(trim) => trim,
                None => return stats,
            }
        } else {
            timeline.set_start_sample(Some(packet_index));
            0
        };

        self.push_packet_slice(timeline, &packet_samples[trim_front..], &mut stats);

        stats
    }

    /// Reconciles packet timing against queue end and returns overlap trim if needed.
    #[inline]
    fn reconcile_packet_timing(
        &self,
        timeline: &mut MicQueueTimeline,
        packet_index: &mut i64,
        packet_len: usize,
        stats: &mut PacketSyncStats,
    ) -> Option<usize> {
        let start = timeline.start_sample()?;
        let queue_end = start.saturating_add(timeline.available() as i64);

        self.absorb_small_jitter(packet_index, queue_end, stats);

        if *packet_index > queue_end {
            self.fill_gap_before_packet(timeline, *packet_index, queue_end, stats);
            return Some(0);
        }
        if *packet_index < queue_end {
            // Packet starts in the past relative to current queue end: trim overlap.
            let overlap = (queue_end - *packet_index) as usize;
            if overlap >= packet_len {
                // Fully overlapped packet, nothing to enqueue.
                return None;
            }
            return Some(overlap);
        }

        Some(0)
    }

    /// Snaps tiny timing differences to queue end to absorb jitter.
    #[inline]
    fn absorb_small_jitter(
        &self,
        packet_index: &mut i64,
        queue_end: i64,
        stats: &mut PacketSyncStats,
    ) {
        let timing_error = (*packet_index).saturating_sub(queue_end);
        let timing_error_abs = timing_error.unsigned_abs() as usize;
        if timing_error_abs == 0 || timing_error_abs > self.jitter_tolerance_samples {
            return;
        }
        *packet_index = queue_end;
        stats.jitter_absorbed_samples = stats
            .jitter_absorbed_samples
            .saturating_add(timing_error_abs);
    }

    /// Inserts silence between queue end and packet start when a gap is detected.
    #[inline]
    fn fill_gap_before_packet(
        &self,
        timeline: &mut MicQueueTimeline,
        packet_index: i64,
        queue_end: i64,
        stats: &mut PacketSyncStats,
    ) {
        let gap = (packet_index - queue_end) as usize;
        if gap == 0 {
            return;
        }
        let dropped = timeline.push_zeros(gap);
        if dropped > 0 {
            stats.dropped_samples = stats.dropped_samples.saturating_add(dropped);
        }
        stats.gap_samples = stats.gap_samples.saturating_add(gap);
    }

    /// Pushes packet samples into timeline queue and tracks dropped samples.
    #[inline]
    fn push_packet_slice(
        &self,
        timeline: &mut MicQueueTimeline,
        slice: &[f32],
        stats: &mut PacketSyncStats,
    ) {
        if slice.is_empty() {
            return;
        }
        let dropped = timeline.push_slice(slice);
        if dropped > 0 {
            stats.dropped_samples = stats.dropped_samples.saturating_add(dropped);
        }
    }

    /// Aligns queued mic samples to the render timeline for the current render packet.
    pub(in super::super) fn align_queue_to_render(
        &mut self,
        timeline: &mut MicQueueTimeline,
        render_sample_index: i64,
    ) -> AlignSyncStats {
        let Some(start) = timeline.start_sample() else {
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
        let available = timeline.available();
        let to_drop = delta.min(available);
        if to_drop > 0 {
            timeline.drop_prefix(to_drop);
        }

        AlignSyncStats {
            late_drop_samples: to_drop,
            leading_missing_samples: delta.saturating_sub(to_drop),
        }
    }

    /// Updates adaptive sync policy from one diagnostics window.
    ///
    /// This updates jitter tolerance, target queue and optional slow offset correction.
    pub(in super::super) fn observe_window(
        &mut self,
        window: SyncWindowStats,
        timeline: &mut MicQueueTimeline,
    ) -> AutoTuneStats {
        self.update_target_queue(window.queue_now_samples);

        let mut stats = AutoTuneStats::default();
        self.update_gap_windows(window);
        self.adjust_jitter_tolerance(&mut stats);
        self.maybe_correct_drift(window, timeline, &mut stats);

        stats.jitter_tolerance_samples = self.jitter_tolerance_samples;
        stats.target_queue_samples = self.target_queue_samples.unwrap_or(0);
        stats.offset_samples = self.offset_samples.unwrap_or(0);
        stats
    }

    /// Updates target queue via EMA from current queue level.
    #[inline]
    fn update_target_queue(&mut self, queue_now_samples: usize) {
        if queue_now_samples == 0 {
            return;
        }

        let queue_now = queue_now_samples as f32;
        self.target_queue_ema_samples = Some(match self.target_queue_ema_samples {
            Some(prev) => (prev * 0.9) + (queue_now * 0.1),
            None => queue_now,
        });
        if let Some(ema) = self.target_queue_ema_samples {
            self.target_queue_samples = Some((ema.round() as usize).max(self.channels));
        }
    }

    /// Classifies recent gap conditions into stable/unstable windows.
    #[inline]
    fn update_gap_windows(&mut self, window: SyncWindowStats) {
        // We treat sustained gaps/late drops as instability and tune tolerance only
        // after repeated windows to avoid reacting to one-off jitter.
        let bad_gap = window.late_drop_samples > 0
            || (window.render_samples > 0
                && (window.gap_samples as f32 / window.render_samples as f32) > 0.0015f32);
        if bad_gap {
            self.gap_bad_windows = self.gap_bad_windows.saturating_add(1);
            self.gap_clean_windows = 0;
            return;
        }
        if window.render_samples > 0 && window.gap_samples == 0 && window.late_drop_samples == 0 {
            self.gap_clean_windows = self.gap_clean_windows.saturating_add(1);
            self.gap_bad_windows = 0;
            return;
        }
        self.gap_bad_windows = 0;
        self.gap_clean_windows = 0;
    }

    /// Adjusts jitter tolerance slowly based on repeated stable/unstable windows.
    #[inline]
    fn adjust_jitter_tolerance(&mut self, stats: &mut AutoTuneStats) {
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
    }

    /// Applies bounded slow offset correction when queue drift persists.
    #[inline]
    fn maybe_correct_drift(
        &mut self,
        window: SyncWindowStats,
        timeline: &mut MicQueueTimeline,
        stats: &mut AutoTuneStats,
    ) {
        let Some(target) = self.target_queue_samples else {
            return;
        };

        // Offset drift correction needs active render packets as timeline anchor.
        // Without render reference we only keep queue stats but avoid retuning offsets.
        if window.render_samples == 0 {
            self.drift_outside_band_windows = 0;
            return;
        }

        let queue_error = window.queue_now_samples as i64 - target as i64;
        if (queue_error.unsigned_abs() as usize) > self.drift_deadband_samples {
            self.drift_outside_band_windows = self.drift_outside_band_windows.saturating_add(1);
        } else {
            self.drift_outside_band_windows = 0;
        }

        if self.drift_outside_band_windows < 3 {
            return;
        }

        let abs_error = queue_error.unsigned_abs() as usize;
        // Correct gradually: only part of the measured error and capped per window.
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
            timeline.shift_start_by_samples(correction);
            stats.offset_correction_samples = correction;
        }
        self.drift_outside_band_windows = 0;
    }
}

/// Converts milliseconds into interleaved sample count for the stream shape.
fn samples_for_ms(sample_rate_hz: u32, channels: usize, ms: u32) -> usize {
    ((sample_rate_hz as usize * channels.max(1) * ms as usize) / 1000).max(channels.max(1))
}
