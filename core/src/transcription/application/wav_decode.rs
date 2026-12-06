use std::path::Path;

use rubato::Resampler;
use rubato::audioadapter_buffers::direct::InterleavedSlice;

use crate::shared::audio::dsp::resampler::create_optional_f32_resampler;
use crate::shared::audio::{AudioSpec, SampleFormat};
use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{DecodedWav, WavSourcePort};

pub fn load_wav_as_mono_16khz_f32(
    wav_source: &dyn WavSourcePort,
    path: &Path,
) -> AppResult<Vec<f32>> {
    let DecodedWav {
        spec,
        interleaved_f32: interleaved,
    } = wav_source.read_f32_interleaved(path)?;

    let frames = interleaved.len() / (spec.channels as usize).max(1);
    let mono = downmix_to_mono(&interleaved, spec.channels as usize, frames);

    let in_spec = AudioSpec {
        sample_rate_hz: spec.sample_rate_hz,
        channels: 1,
        sample_format: SampleFormat::Float32,
    };
    let out_spec = AudioSpec {
        sample_rate_hz: 16_000,
        channels: 1,
        sample_format: SampleFormat::Float32,
    };

    let Some(mut resampler) =
        create_optional_f32_resampler(in_spec, out_spec).map_err(AppError::invalid_input)?
    else {
        return Ok(mono);
    };

    resample_mono_f32(&mut resampler, &mono).map_err(AppError::invalid_input)
}

fn downmix_to_mono(samples: &[f32], channels: usize, frames: usize) -> Vec<f32> {
    if channels <= 1 {
        return samples.to_vec();
    }

    let mut out = Vec::with_capacity(frames);
    for frame in 0..frames {
        let start = frame * channels;
        let end = start + channels;
        let mut sum = 0.0f32;
        for &s in &samples[start..end] {
            sum += s;
        }
        out.push(sum / channels as f32);
    }
    out
}

/// The whole clip in one pass, with the resampler's startup delay trimmed and
/// no padding after it: the output lines up with the input sample for sample.
fn resample_mono_f32(resampler: &mut rubato::Async<f32>, mono: &[f32]) -> Result<Vec<f32>, String> {
    let input =
        InterleavedSlice::new(mono, 1, mono.len()).map_err(|e| format!("resampler input: {e}"))?;
    let output = resampler
        .process_all(&input, mono.len(), None)
        .map_err(|e| format!("resampler process failed: {e:?}"))?;
    Ok(output.take_data())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::domain::TranscriptionRunWavRef;

    /// A WAV source that returns the same audio for any path.
    struct Tone(DecodedWav);

    impl WavSourcePort for Tone {
        fn is_file(&self, _: &Path) -> bool {
            true
        }
        fn read_f32_interleaved(&self, _: &Path) -> AppResult<DecodedWav> {
            Ok(DecodedWav {
                spec: self.0.spec,
                interleaved_f32: self.0.interleaved_f32.clone(),
            })
        }
        fn fingerprint(&self, _: &Path) -> AppResult<TranscriptionRunWavRef> {
            unimplemented!()
        }
    }

    fn sine(rate: u32, hz: f32, frames: usize) -> impl Iterator<Item = f32> {
        (0..frames).map(move |n| 0.5 * (std::f32::consts::TAU * hz * n as f32 / rate as f32).sin())
    }

    fn decode(rate: u32, channels: u16, interleaved: Vec<f32>) -> Vec<f32> {
        let source = Tone(DecodedWav {
            spec: AudioSpec {
                sample_rate_hz: rate,
                channels,
                sample_format: SampleFormat::Float32,
            },
            interleaved_f32: interleaved,
        });
        load_wav_as_mono_16khz_f32(&source, Path::new("tone.wav")).unwrap()
    }

    /// A 48 kHz stereo WAV becomes 16 kHz mono of the same duration, with the
    /// tone in place from the first sample to the last: the model hears what
    /// the WAV holds, without the resampler's delay in front of it.
    #[test]
    fn a_wav_is_resampled_to_16_khz_mono_in_time_and_in_tune() {
        let frames = 96_000;
        let stereo: Vec<f32> = sine(48_000, 440., frames)
            .flat_map(|sample| [sample, sample])
            .collect();
        let out = decode(48_000, 2, stereo);

        assert_eq!(out.len(), frames / 3);
        let expected: Vec<f32> = sine(16_000, 440., out.len()).collect();
        // The filter rings briefly at the clip's edges. In between, the tone is
        // at most one input sample (21 µs) late, which at 440 Hz is an error
        // under 0.03; the resampler's whole delay would be over 0.4.
        let worst = out[64..out.len() - 64]
            .iter()
            .zip(&expected[64..out.len() - 64])
            .fold(0f32, |worst, (got, want)| worst.max((got - want).abs()));
        assert!(worst < 0.03, "worst error {worst}");
    }

    #[test]
    fn a_16_khz_mono_wav_is_returned_as_it_is() {
        let tone: Vec<f32> = sine(16_000, 440., 16_000).collect();
        assert_eq!(decode(16_000, 1, tone.clone()), tone);
    }
}
