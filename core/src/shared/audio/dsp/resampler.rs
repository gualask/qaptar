use rubato::SincInterpolationType;

pub const RESAMPLER_CHUNK_IN_FRAMES: usize = 1024;

/// How many input samples a sinc of the table spans.
const SINC_LEN: usize = 256;

/// The points the sinc table has between two input samples when it is read
/// with `Cubic`: rubato's own starting value.
const CUBIC_FACTOR: usize = 128;

/// The most a table read with `Nearest` weighs.
const MAX_EXACT_TABLE_BYTES: usize = 1 << 20;

/// The most points such a table has between two input samples. From 44.1 to
/// 192 kHz, the widest of the usual rates, it takes 640.
const MAX_EXACT_FACTOR: usize = MAX_EXACT_TABLE_BYTES / (SINC_LEN * size_of::<f32>());

pub fn create_optional_f32_resampler(
    in_spec: crate::shared::audio::AudioSpec,
    out_spec: crate::shared::audio::AudioSpec,
) -> Result<Option<rubato::Async<f32>>, String> {
    if in_spec.sample_rate_hz == out_spec.sample_rate_hz {
        return Ok(None);
    }
    let (interpolation, oversampling_factor) =
        sinc_reading(in_spec.sample_rate_hz, out_spec.sample_rate_hz);
    sinc_resampler(
        in_spec.sample_rate_hz,
        out_spec.sample_rate_hz,
        out_spec.channels as usize,
        interpolation,
        oversampling_factor,
    )
    .map(Some)
}

/// How the resampler reads its sinc table between two input samples, and
/// how many points the table has there.
///
/// Between two fixed rates an output sample falls on one of a few positions
/// between two input samples: as many as the numerator of the out/in ratio
/// in lowest terms, 160 from 44.1 to 48 kHz. A table with a multiple of them
/// has a point on each, and rubato's `Nearest` reads there the exact sinc,
/// one for each sample, where `Cubic` works one out of four (see rubato's
/// `SincInterpolationType`). The table takes the first multiple from
/// `CUBIC_FACTOR` up: when the numerator divides it, as from 48 to 16 kHz,
/// the table is `Cubic`'s and so is a mono output, bit for bit; with more
/// channels `Cubic` sums its four sincs before it reads the audio, and the
/// outputs differ in the rounding of the last bit. A ratio that would need
/// more than `MAX_EXACT_FACTOR` points stays on `Cubic`.
fn sinc_reading(in_rate_hz: u32, out_rate_hz: u32) -> (SincInterpolationType, usize) {
    let numerator = out_rate_hz
        .checked_div(gcd(in_rate_hz, out_rate_hz))
        .unwrap_or(0) as usize;
    match CUBIC_FACTOR.checked_next_multiple_of(numerator) {
        Some(factor) if factor <= MAX_EXACT_FACTOR => (SincInterpolationType::Nearest, factor),
        _ => (SincInterpolationType::Cubic, CUBIC_FACTOR),
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn sinc_resampler(
    in_rate_hz: u32,
    out_rate_hz: u32,
    channels: usize,
    interpolation: SincInterpolationType,
    oversampling_factor: usize,
) -> Result<rubato::Async<f32>, String> {
    let params = rubato::SincInterpolationParameters {
        sinc_len: SINC_LEN,
        f_cutoff: Some(0.95),
        oversampling_factor,
        interpolation,
        window: rubato::WindowFunction::BlackmanHarris2,
    };
    rubato::Async::<f32>::new_sinc(
        out_rate_hz as f64 / in_rate_hz as f64,
        1.0,
        &params,
        RESAMPLER_CHUNK_IN_FRAMES,
        channels,
        rubato::FixedAsync::Input,
    )
    .map_err(|e| format!("resampler init failed: {e:?}"))
}

#[cfg(test)]
mod tests {
    use rubato::Resampler;
    use rubato::audioadapter_buffers::direct::InterleavedSlice;

    use super::*;
    use crate::shared::audio::{AudioSpec, SampleFormat};

    fn mono(sample_rate_hz: u32) -> AudioSpec {
        AudioSpec {
            sample_rate_hz,
            channels: 1,
            sample_format: SampleFormat::Float32,
        }
    }

    /// The whole of a mono signal through a resampler.
    fn resampled(mut resampler: rubato::Async<f32>, signal: &[f32]) -> Vec<f32> {
        let input = InterleavedSlice::new(signal, 1, signal.len()).unwrap();
        resampler
            .process_all(&input, signal.len(), None)
            .unwrap()
            .take_data()
    }

    /// The resampler Qaptar makes between two rates.
    fn made_for(in_rate_hz: u32, out_rate_hz: u32) -> rubato::Async<f32> {
        create_optional_f32_resampler(mono(in_rate_hz), mono(out_rate_hz))
            .unwrap()
            .unwrap()
    }

    /// Two seconds of noise over the whole band, the same at every run.
    fn noise(sample_rate_hz: u32) -> Vec<f32> {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        (0..2 * sample_rate_hz)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                ((state >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0) * 0.4
            })
            .collect()
    }

    #[test]
    fn the_table_has_a_point_where_each_output_sample_falls() {
        use SincInterpolationType::{Cubic, Nearest};

        for (in_rate, out_rate, reading) in [
            (48_000, 16_000, (Nearest, 128)),
            (96_000, 16_000, (Nearest, 128)),
            (8_000, 16_000, (Nearest, 128)),
            (44_100, 16_000, (Nearest, 160)),
            (88_200, 16_000, (Nearest, 160)),
            (22_050, 16_000, (Nearest, 320)),
            (44_100, 48_000, (Nearest, 160)),
            (48_000, 44_100, (Nearest, 147)),
            (44_100, 192_000, (Nearest, 640)),
            (44_099, 16_000, (Cubic, 128)),
        ] {
            assert_eq!(
                sinc_reading(in_rate, out_rate),
                reading,
                "{in_rate} to {out_rate}"
            );
        }
    }

    /// Where the table is `Cubic`'s, reading it with `Nearest` changes no
    /// sample of a mono output.
    #[test]
    fn on_the_cubic_table_the_output_is_the_cubic_one_bit_for_bit() {
        for (in_rate, out_rate) in [
            (48_000, 16_000),
            (96_000, 16_000),
            (32_000, 16_000),
            (8_000, 16_000),
        ] {
            let signal = noise(in_rate);
            let cubic = sinc_resampler(
                in_rate,
                out_rate,
                1,
                SincInterpolationType::Cubic,
                CUBIC_FACTOR,
            )
            .unwrap();

            let made = resampled(made_for(in_rate, out_rate), &signal);
            let before = resampled(cubic, &signal);

            assert!(!made.is_empty());
            assert!(
                made.iter()
                    .map(|s| s.to_bits())
                    .eq(before.iter().map(|s| s.to_bits())),
                "{in_rate} to {out_rate}"
            );
        }
    }

    /// Between rates that need their own table a 1 kHz tone comes out a
    /// 1 kHz tone of the same level: one table point off would move the
    /// samples by more than four times the error allowed here.
    #[test]
    fn between_rates_with_their_own_table_a_tone_stays_a_tone() {
        for (in_rate, out_rate) in [(44_100, 48_000), (48_000, 44_100), (44_100, 16_000)] {
            let tone: Vec<f32> = (0..2 * in_rate)
                .map(|n| {
                    (0.5 * (std::f64::consts::TAU * 1_000.0 * f64::from(n) / f64::from(in_rate))
                        .sin()) as f32
                })
                .collect();

            let out = resampled(made_for(in_rate, out_rate), &tone);

            // Away from the ends, where the filter fills and empties.
            let steady = 2_000..out.len() - 2_000;
            let phase = |n: usize| std::f64::consts::TAU * 1_000.0 * n as f64 / f64::from(out_rate);
            // The 1 kHz tone nearest to the output, by least squares.
            let (mut ss, mut sc, mut cc, mut xs, mut xc) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for n in steady.clone() {
                let (sin, cos, x) = (phase(n).sin(), phase(n).cos(), f64::from(out[n]));
                ss += sin * sin;
                sc += sin * cos;
                cc += cos * cos;
                xs += x * sin;
                xc += x * cos;
            }
            let det = ss * cc - sc * sc;
            let (a, b) = ((xs * cc - xc * sc) / det, (xc * ss - xs * sc) / det);
            let off = steady
                .map(|n| (f64::from(out[n]) - a * phase(n).sin() - b * phase(n).cos()).abs())
                .fold(0.0, f64::max);

            assert!(
                (a.hypot(b) - 0.5).abs() < 1e-3,
                "{in_rate} to {out_rate}: level {}",
                a.hypot(b)
            );
            assert!(off < 1e-4, "{in_rate} to {out_rate}: {off:e} off the tone");
        }
    }

    #[test]
    fn create_optional_f32_resampler_none_when_same_rate() {
        let spec = AudioSpec {
            sample_rate_hz: 48_000,
            channels: 2,
            sample_format: SampleFormat::Float32,
        };
        assert!(create_optional_f32_resampler(spec, spec).unwrap().is_none());
    }

    #[test]
    fn create_optional_f32_resampler_some_when_rate_differs() {
        let in_spec = AudioSpec {
            sample_rate_hz: 48_000,
            channels: 2,
            sample_format: SampleFormat::Float32,
        };
        let out_spec = AudioSpec {
            sample_rate_hz: 44_100,
            channels: 2,
            sample_format: SampleFormat::Float32,
        };
        assert!(
            create_optional_f32_resampler(in_spec, out_spec)
                .unwrap()
                .is_some()
        );
    }
}
