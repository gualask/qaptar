use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32};

use crate::recording::domain::OnLevelMeter;

#[derive(Clone)]
pub struct RecordingControls {
    pub stop: Arc<AtomicBool>,
    pub meter_enabled: Arc<AtomicBool>,
    pub render_gain_amp_bits: Arc<AtomicU32>,
    pub mic_gain_amp_bits: Arc<AtomicU32>,
    /// Called once by the recorder after its streams are running.
    pub on_started: Arc<dyn Fn() + Send + Sync>,
    pub on_level_meter: Option<OnLevelMeter>,
}
