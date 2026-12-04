use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use qaptar_core::{
    recording::{
        RecordingState,
        domain::{LevelMeterSample, LevelMeterSource, OnLevelMeter},
    },
    shared::kernel::logging::now_ms,
};
use rune::Tx;

use super::RecordingHost;

const SAMPLE_MS: u64 = 100;
pub const HISTORY_MS: u64 = 30_000;

#[derive(Default)]
pub struct LiveRecording {
    samples: Arc<Mutex<[Option<LevelMeterSample>; 2]>>,
    pub elapsed: u64,
    pub levels: [Option<LevelMeterSample>; 2],
    pub history: VecDeque<(u64, [Option<f32>; 2])>,
}

impl LiveRecording {
    pub fn callback(&self) -> OnLevelMeter {
        let samples = Arc::clone(&self.samples);
        Arc::new(move |sample| {
            let channel = match sample.source {
                LevelMeterSource::Output => 0,
                LevelMeterSource::Mic => 1,
            };
            if let Ok(mut samples) = samples.try_lock() {
                samples[channel] = Some(sample);
            }
        })
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

pub fn poll<S: RecordingHost>(state: &mut S, _: f64, tx: &mut Tx) -> bool {
    let RecordingState::Recording { started_at_ms, .. } = state.recording().state else {
        return false;
    };
    let now = now_ms();
    let live = &mut state.recording_mut().live;
    if let Some((last, _)) = live.history.back() {
        let dt = now.saturating_sub(*last);
        if dt < SAMPLE_MS {
            tx.wake_after(Duration::from_millis(SAMPLE_MS - dt));
            return false;
        }
    }
    tx.wake_after(Duration::from_millis(SAMPLE_MS));
    live.elapsed = now.saturating_sub(started_at_ms) / 1000;
    if let Ok(samples) = live.samples.try_lock() {
        live.levels = samples.map(|sample| {
            sample.filter(|sample| {
                now.saturating_sub(sample.ts_ms) < 400
                    && sample.rms_dbfs.is_finite()
                    && sample.peak_dbfs.is_finite()
            })
        });
    }
    live.history.push_back((
        now,
        live.levels
            .map(|sample| sample.map(|sample| sample.rms_dbfs)),
    ));
    while live
        .history
        .front()
        .is_some_and(|(at, _)| now.saturating_sub(*at) > HISTORY_MS)
    {
        live.history.pop_front();
    }
    true
}
