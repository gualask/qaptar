use crate::features::recording::domain::{LevelMeterSample, LevelMeterSource, RecordingControls};

pub(super) fn emit_meter_sample(
    controls: &RecordingControls,
    source: LevelMeterSource,
    ts_ms: u64,
    rms_dbfs: f32,
    peak_dbfs: f32,
) {
    if let Some(cb) = controls.on_level_meter.as_ref() {
        cb(LevelMeterSample {
            source,
            ts_ms,
            rms_dbfs,
            peak_dbfs,
        });
    }
}
