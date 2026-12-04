use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::Arc;

use crate::features::recording::domain::OnLevelMeter;

#[derive(Clone)]
pub struct RecordingControls {
    pub stop: Arc<AtomicBool>,
    pub meter_enabled: Arc<AtomicBool>,
    pub render_gain_amp_bits: Arc<AtomicU32>,
    pub mic_gain_amp_bits: Arc<AtomicU32>,
    pub on_level_meter: Option<OnLevelMeter>,
}
