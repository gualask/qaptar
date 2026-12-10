use std::time::{Duration, Instant};

pub struct Meter {
    interval: Duration,
    last_emit: Instant,
}

#[derive(Debug, Clone, Copy)]
pub struct MeterLevels {
    pub ts_ms: u64,
    pub rms_dbfs: f32,
    pub peak_dbfs: f32,
}

impl Meter {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last_emit: Instant::now()
                .checked_sub(interval)
                .unwrap_or_else(Instant::now),
        }
    }

    pub fn update(&mut self, samples: &[f32]) -> Option<MeterLevels> {
        if self.last_emit.elapsed() < self.interval {
            return None;
        }
        self.last_emit = Instant::now();

        let (rms_dbfs, peak_dbfs) = levels_dbfs_with_gain(samples, 1.0);
        Some(MeterLevels {
            ts_ms: now_ms(),
            rms_dbfs,
            peak_dbfs,
        })
    }

    pub fn update_with_gain(&mut self, samples: &[f32], gain: f32) -> Option<MeterLevels> {
        if self.last_emit.elapsed() < self.interval {
            return None;
        }
        self.last_emit = Instant::now();

        let (rms_dbfs, peak_dbfs) = levels_dbfs_with_gain(samples, gain);
        Some(MeterLevels {
            ts_ms: now_ms(),
            rms_dbfs,
            peak_dbfs,
        })
    }
}

fn levels_dbfs_with_gain(samples: &[f32], gain: f32) -> (f32, f32) {
    let (rms_amp, peak_amp) = levels_amp(samples);
    let gain = if gain.is_finite() { gain.abs() } else { 1.0 };
    let rms_amp = rms_amp * gain;
    let peak_amp = peak_amp * gain;
    (amp_to_dbfs(rms_amp), amp_to_dbfs(peak_amp))
}

/// The RMS and the peak of the samples, as amplitudes: both 0 when there are
/// none.
pub fn levels_amp(samples: &[f32]) -> (f32, f32) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }

    let mut sum_sq = 0.0f64;
    let mut peak = 0.0f32;
    for &v in samples {
        let a = v.abs();
        if a > peak {
            peak = a;
        }
        sum_sq += (v as f64) * (v as f64);
    }

    let mean_sq = sum_sq / (samples.len().max(1) as f64);
    let rms = mean_sq.sqrt() as f32;
    (rms.max(0.0), peak.max(0.0))
}

fn amp_to_dbfs(amp: f32) -> f32 {
    // Avoid -inf and NaNs; clamp to a reasonable floor for UI.
    const FLOOR_DB: f32 = -120.0;
    let amp = amp.max(1e-9);
    let db = 20.0 * amp.log10();
    db.clamp(FLOOR_DB, 0.0)
}

fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_levels_are_finite() {
        let mut m = Meter::new(Duration::from_millis(0));
        let samples = [0.0f32, 0.25, -0.25, 0.5, -0.5];
        let v = m.update(&samples).expect("should emit immediately");
        assert!(v.rms_dbfs.is_finite());
        assert!(v.peak_dbfs.is_finite());
        assert!(v.rms_dbfs <= 0.0);
        assert!(v.peak_dbfs <= 0.0);
    }
}
