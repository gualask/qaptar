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
    shared::kernel::clock::now_ms,
};
use rune::Tx;

use super::RecordingHost;

const SAMPLE_MS: u64 = 100;
pub const HISTORY_MS: u64 = 30_000;
/// How long a meter keeps showing its highest peak before it falls.
const PEAK_HOLD_MS: u64 = 1_500;
/// How long a meter keeps warning that the signal clipped.
const CLIP_HOLD_MS: u64 = 2_000;
/// A peak at or above this level clips.
const CLIP_DBFS: f32 = -0.1;

/// The level of each channel in dBFS, with the time it was read at.
pub type History = VecDeque<(u64, [Option<f32>; 2])>;

#[derive(Default)]
pub struct LiveRecording {
    samples: Arc<Mutex<[Option<LevelMeterSample>; 2]>>,
    pub elapsed: u64,
    pub levels: [Option<LevelMeterSample>; 2],
    pub history: History,
    /// Per channel, the peak a meter holds and whether it clipped lately.
    pub holds: [PeakHold; 2],
}

/// The peak a meter holds for a moment, as meters on mixers do.
#[derive(Clone, Copy, Default)]
pub struct PeakHold {
    pub peak_dbfs: Option<f32>,
    until_ms: u64,
    clip_until_ms: u64,
    pub clipping: bool,
}

impl PeakHold {
    fn update(&mut self, sample: Option<LevelMeterSample>, now: u64) {
        let peak = sample.map(|sample| sample.peak_dbfs);
        if let Some(peak) = peak {
            if peak >= CLIP_DBFS {
                self.clip_until_ms = now + CLIP_HOLD_MS;
            }
            if self.peak_dbfs.is_none_or(|held| peak >= held) || now >= self.until_ms {
                self.peak_dbfs = Some(peak);
                self.until_ms = now + PEAK_HOLD_MS;
            }
        } else if now >= self.until_ms {
            self.peak_dbfs = None;
        }
        self.clipping = now < self.clip_until_ms;
    }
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
    for (hold, sample) in live.holds.iter_mut().zip(live.levels) {
        hold.update(sample, now);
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
