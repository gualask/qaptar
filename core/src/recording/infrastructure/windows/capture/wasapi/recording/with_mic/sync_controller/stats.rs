/// Stats emitted while inserting timed mic packets in the queue timeline.
#[derive(Debug, Clone, Copy, Default)]
pub(in super::super) struct PacketSyncStats {
    pub(in super::super) dropped_samples: usize,
    pub(in super::super) gap_samples: usize,
    pub(in super::super) jitter_absorbed_samples: usize,
}

/// Stats emitted while aligning queued mic samples to render timeline.
#[derive(Debug, Clone, Copy, Default)]
pub(in super::super) struct AlignSyncStats {
    pub(in super::super) late_drop_samples: usize,
    pub(in super::super) leading_missing_samples: usize,
}

/// Autotuning outputs computed once per diagnostics window.
#[derive(Debug, Clone, Copy, Default)]
pub(in super::super) struct AutoTuneStats {
    pub(in super::super) jitter_tolerance_samples: usize,
    pub(in super::super) target_queue_samples: usize,
    pub(in super::super) offset_samples: i64,
    pub(in super::super) offset_correction_samples: i64,
    pub(in super::super) jitter_tolerance_up_samples: usize,
    pub(in super::super) jitter_tolerance_down_samples: usize,
}

/// Inputs observed over a diagnostics window for sync policy updates.
#[derive(Debug, Clone, Copy, Default)]
pub(in super::super) struct SyncWindowStats {
    pub(in super::super) render_samples: usize,
    pub(in super::super) queue_now_samples: usize,
    pub(in super::super) gap_samples: usize,
    pub(in super::super) late_drop_samples: usize,
}
