use std::path::Path;

use crate::shared::audio::dsp::FrameConverter;
use crate::shared::audio::{AudioSpec, SampleFormat};
use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{ENGINE_SAMPLE_RATE_HZ, WavSourcePort};

/// The WAV as the mono audio the engine transcribes, read and converted a
/// second at a time: only the result is held whole, never the WAV as it is
/// on disk. The result is the one-pass conversion of the whole WAV.
pub fn load_wav_as_mono_16khz_f32(
    wav_source: &dyn WavSourcePort,
    path: &Path,
) -> AppResult<Vec<f32>> {
    let mut wav = wav_source.open_frames(path)?;
    let spec = wav.spec();
    let engine_spec = AudioSpec::new(ENGINE_SAMPLE_RATE_HZ, 1, SampleFormat::Float32);
    let mut converter =
        FrameConverter::create_for_clip(spec, engine_spec).map_err(AppError::invalid_input)?;
    let frames_out = converter.clip_output_frames(wav.total_frames());
    let mut out = Vec::with_capacity(usize::try_from(frames_out).unwrap_or(0));

    let block_frames = spec.sample_rate_hz.max(1) as usize;
    loop {
        let block = wav.read_next(block_frames)?;
        if block.is_empty() {
            break;
        }
        converter
            .push(&block, &mut out)
            .map_err(AppError::invalid_input)?;
    }
    converter
        .finish(&mut out)
        .map_err(AppError::invalid_input)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::application::ports::WavFrames;
    use crate::transcription::domain::TranscriptionRunWavRef;

    /// A WAV source that returns the same audio for any path.
    struct Tone {
        spec: AudioSpec,
        interleaved: Vec<f32>,
    }

    /// `Tone`'s audio, read from the start.
    struct Clip {
        spec: AudioSpec,
        rest: std::vec::IntoIter<f32>,
    }

    impl WavFrames for Clip {
        fn spec(&self) -> AudioSpec {
            self.spec
        }
        fn total_frames(&self) -> u64 {
            (self.rest.len() / usize::from(self.spec.channels)) as u64
        }
        fn read_next(&mut self, frames: usize) -> AppResult<Vec<f32>> {
            let samples = frames * usize::from(self.spec.channels);
            Ok(self.rest.by_ref().take(samples).collect())
        }
    }

    impl WavSourcePort for Tone {
        fn is_file(&self, _: &Path) -> bool {
            true
        }
        fn open_frames(&self, _: &Path) -> AppResult<Box<dyn WavFrames>> {
            Ok(Box::new(Clip {
                spec: self.spec,
                rest: self.interleaved.clone().into_iter(),
            }))
        }
        fn fingerprint(&self, _: &Path) -> AppResult<TranscriptionRunWavRef> {
            unimplemented!()
        }
    }

    fn sine(rate: u32, hz: f32, frames: usize) -> impl Iterator<Item = f32> {
        (0..frames).map(move |n| 0.5 * (std::f32::consts::TAU * hz * n as f32 / rate as f32).sin())
    }

    fn decode(rate: u32, channels: u16, interleaved: Vec<f32>) -> Vec<f32> {
        let source = Tone {
            spec: AudioSpec {
                sample_rate_hz: rate,
                channels,
                sample_format: SampleFormat::Float32,
            },
            interleaved,
        };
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
