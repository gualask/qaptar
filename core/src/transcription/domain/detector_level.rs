use crate::shared::audio::dsp::meter::levels_amp;

/// The RMS a chunk is brought to for the speech detector: -20 dBFS, where
/// speech recorded at a normal level already sits.
const DETECTOR_RMS: f32 = 0.1;

/// The peak a chunk brought to `DETECTOR_RMS` stays under.
const PEAK_CEILING: f32 = 0.99;

/// The chunk as the speech detector hears it: at `DETECTOR_RMS`, or lower
/// when its peak would pass `PEAK_CEILING`. Silence stays silence.
///
/// The detector's answer depends on the level: in weak or far speech that the
/// model transcribes, it hears none.
pub fn at_detector_level(audio_16khz_mono_f32: &[f32]) -> Vec<f32> {
    let (rms, peak) = levels_amp(audio_16khz_mono_f32);
    let gain = (DETECTOR_RMS / rms).min(PEAK_CEILING / peak);
    if !gain.is_finite() {
        return audio_16khz_mono_f32.to_vec();
    }
    audio_16khz_mono_f32
        .iter()
        .map(|&sample| sample * gain)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{DETECTOR_RMS, PEAK_CEILING, at_detector_level};
    use crate::shared::audio::dsp::meter::levels_amp;

    /// A second of a 200 Hz tone of the given peak.
    fn tone(peak: f32) -> Vec<f32> {
        (0..16_000)
            .map(|i| peak * (std::f32::consts::TAU * 200.0 * i as f32 / 16_000.0).sin())
            .collect()
    }

    #[test]
    fn weak_and_loud_audio_come_out_at_the_same_level() {
        for peak in [0.0001, 0.01, 0.9] {
            let (rms, _) = levels_amp(&at_detector_level(&tone(peak)));

            assert!((rms - DETECTOR_RMS).abs() < 1e-4, "peak {peak}: rms {rms}");
        }
    }

    #[test]
    fn every_sample_takes_the_same_gain() {
        let audio = tone(0.001);
        let heard = at_detector_level(&audio);
        let gain = heard[20] / audio[20];

        assert_eq!(heard.len(), audio.len());
        for (heard, recorded) in heard.iter().zip(&audio) {
            assert!((heard - recorded * gain).abs() < 1e-6);
        }
    }

    #[test]
    fn a_peak_far_above_the_rest_stays_under_full_scale() {
        let mut audio = tone(0.0001);
        audio[8_000] = 0.5;

        let (rms, peak) = levels_amp(&at_detector_level(&audio));

        assert!((peak - PEAK_CEILING).abs() < 1e-4, "peak {peak}");
        assert!(rms < DETECTOR_RMS, "rms {rms}");
    }

    #[test]
    fn silence_stays_silence() {
        assert_eq!(at_detector_level(&[0.0; 16_000]), [0.0; 16_000]);
        assert_eq!(at_detector_level(&[]), [0.0f32; 0]);
    }
}
