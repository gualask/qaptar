use std::time::Duration;

use super::{MicQueueTimeline, SyncController, SyncWindowStats};

#[test]
fn push_packet_absorbs_small_jitter_without_gap() {
    let mut ctrl = SyncController::new(48_000, 2, Duration::from_secs(2));
    let mut timeline = MicQueueTimeline::new(100_000);
    let packet = vec![0.25f32; 960];

    let first = ctrl.push_timed_packet(&mut timeline, 0, &packet);
    assert_eq!(first.gap_samples, 0);
    assert_eq!(first.jitter_absorbed_samples, 0);
    assert_eq!(timeline.available(), 960);

    let second = ctrl.push_timed_packet(&mut timeline, 970, &packet);
    assert_eq!(second.gap_samples, 0);
    assert_eq!(second.jitter_absorbed_samples, 10);
    assert_eq!(timeline.available(), 1_920);
}

#[test]
fn observe_window_increases_tolerance_after_persistent_gaps() {
    let mut ctrl = SyncController::new(48_000, 2, Duration::from_secs(2));
    let mut timeline = MicQueueTimeline::new(100_000);
    timeline.set_start_sample(Some(0));

    let base = ctrl.observe_window(
        SyncWindowStats {
            render_samples: 192_000,
            queue_now_samples: 5_000,
            gap_samples: 0,
            late_drop_samples: 0,
        },
        &mut timeline,
    );
    let _ = ctrl.observe_window(
        SyncWindowStats {
            render_samples: 192_000,
            queue_now_samples: 5_000,
            gap_samples: 2_000,
            late_drop_samples: 0,
        },
        &mut timeline,
    );
    let tuned = ctrl.observe_window(
        SyncWindowStats {
            render_samples: 192_000,
            queue_now_samples: 5_000,
            gap_samples: 2_000,
            late_drop_samples: 0,
        },
        &mut timeline,
    );
    assert!(tuned.jitter_tolerance_samples > base.jitter_tolerance_samples);
    assert!(tuned.jitter_tolerance_up_samples > 0);
}

#[test]
fn observe_window_applies_slow_offset_correction_on_persistent_queue_error() {
    let mut ctrl = SyncController::new(48_000, 2, Duration::from_secs(2));
    let mut timeline = MicQueueTimeline::new(100_000);
    timeline.set_start_sample(Some(5_000));
    let _ = ctrl.establish_offset_from_render(5_000, &mut timeline);

    let _ = ctrl.observe_window(
        SyncWindowStats {
            render_samples: 192_000,
            queue_now_samples: 5_000,
            gap_samples: 0,
            late_drop_samples: 0,
        },
        &mut timeline,
    );
    let _ = ctrl.observe_window(
        SyncWindowStats {
            render_samples: 192_000,
            queue_now_samples: 9_000,
            gap_samples: 0,
            late_drop_samples: 0,
        },
        &mut timeline,
    );
    let _ = ctrl.observe_window(
        SyncWindowStats {
            render_samples: 192_000,
            queue_now_samples: 9_000,
            gap_samples: 0,
            late_drop_samples: 0,
        },
        &mut timeline,
    );
    let corrected = ctrl.observe_window(
        SyncWindowStats {
            render_samples: 192_000,
            queue_now_samples: 9_000,
            gap_samples: 0,
            late_drop_samples: 0,
        },
        &mut timeline,
    );

    assert!(corrected.offset_correction_samples < 0);
}

#[test]
fn observe_window_does_not_correct_offset_without_render_anchor() {
    let mut ctrl = SyncController::new(48_000, 2, Duration::from_secs(2));
    let mut timeline = MicQueueTimeline::new(100_000);
    timeline.set_start_sample(Some(5_000));
    let _ = ctrl.establish_offset_from_render(5_000, &mut timeline);

    let _ = ctrl.observe_window(
        SyncWindowStats {
            render_samples: 192_000,
            queue_now_samples: 5_000,
            gap_samples: 0,
            late_drop_samples: 0,
        },
        &mut timeline,
    );
    let a = ctrl.observe_window(
        SyncWindowStats {
            render_samples: 0,
            queue_now_samples: 9_000,
            gap_samples: 0,
            late_drop_samples: 0,
        },
        &mut timeline,
    );
    let b = ctrl.observe_window(
        SyncWindowStats {
            render_samples: 0,
            queue_now_samples: 9_000,
            gap_samples: 0,
            late_drop_samples: 0,
        },
        &mut timeline,
    );
    let c = ctrl.observe_window(
        SyncWindowStats {
            render_samples: 0,
            queue_now_samples: 9_000,
            gap_samples: 0,
            late_drop_samples: 0,
        },
        &mut timeline,
    );

    assert_eq!(a.offset_correction_samples, 0);
    assert_eq!(b.offset_correction_samples, 0);
    assert_eq!(c.offset_correction_samples, 0);
}
