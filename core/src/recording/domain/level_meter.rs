use std::sync::Arc;

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LevelMeterSource {
    Output,
    Mic,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct LevelMeterSample {
    pub source: LevelMeterSource,
    pub ts_ms: u64,
    pub rms_dbfs: f32,
    pub peak_dbfs: f32,
}

pub type OnLevelMeter = Arc<dyn Fn(LevelMeterSample) + Send + Sync + 'static>;
