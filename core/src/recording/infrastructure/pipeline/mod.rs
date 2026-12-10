use std::path::Path;

use crate::shared::audio::dsp::{FrameConverter, TpdfDither, seed_from_time};
use crate::shared::audio::{AudioSpec, SampleFormat};
use crate::shared::wav::WavWriter;

mod output;

/// A capture stream on its way to the WAV: converted to the WAV's rate and
/// channels, then encoded.
pub struct AudioPipeline {
    out_spec: AudioSpec,
    converter: FrameConverter,
    writer: WavWriter,
    dither: Option<TpdfDither>,
    converted: Vec<f32>,
    tmp_pcm16: Vec<i16>,
}

impl AudioPipeline {
    pub fn create(path: &Path, in_spec: AudioSpec, out_spec: AudioSpec) -> Result<Self, String> {
        let dither = match out_spec.sample_format {
            SampleFormat::Pcm16 => Some(TpdfDither::new(seed_from_time())),
            SampleFormat::Float32 => None,
        };

        // Create the converter before the writer so its failure doesn't
        // leave an empty WAV file on disk.
        let converter = FrameConverter::create(in_spec, out_spec)?;
        let writer =
            WavWriter::create(path, out_spec).map_err(|e| format!("wav create failed: {e:?}"))?;

        Ok(Self {
            out_spec,
            converter,
            writer,
            dither,
            converted: Vec::new(),
            tmp_pcm16: Vec::new(),
        })
    }

    pub fn push_interleaved_f32(&mut self, input: &[f32]) -> Result<(), String> {
        self.converted.clear();
        self.converter.push(input, &mut self.converted)?;
        self.write_converted()
    }

    pub fn finalize(mut self) -> Result<(), String> {
        self.converted.clear();
        self.converter.flush(&mut self.converted)?;
        self.write_converted()?;
        self.writer
            .finalize()
            .map_err(|e| format!("wav finalize failed: {e:?}"))
    }

    fn write_converted(&mut self) -> Result<(), String> {
        if self.converted.is_empty() {
            return Ok(());
        }
        output::write_output_f32_interleaved(
            &mut self.writer,
            self.out_spec,
            &mut self.tmp_pcm16,
            &mut self.dither,
            &self.converted,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::wav::WavReader;

    fn float(sample_rate_hz: u32, channels: u16) -> AudioSpec {
        AudioSpec {
            sample_rate_hz,
            channels,
            sample_format: SampleFormat::Float32,
        }
    }

    fn pcm16(sample_rate_hz: u32, channels: u16) -> AudioSpec {
        AudioSpec::new(sample_rate_hz, channels, SampleFormat::Pcm16)
    }

    /// One 16-bit step. The dither moves a sample by less than one step and
    /// the rounding by half a step at most.
    const STEP: f32 = 1. / 32768.;

    /// Pushes `callbacks` through a pipeline into a WAV and reads it back.
    fn written(
        name: &str,
        in_spec: AudioSpec,
        out_spec: AudioSpec,
        callbacks: &[&[f32]],
    ) -> Vec<f32> {
        let path =
            std::env::temp_dir().join(format!("qaptar-pipeline-{name}-{}.wav", std::process::id()));
        let mut pipeline = AudioPipeline::create(&path, in_spec, out_spec).unwrap();
        for callback in callbacks {
            pipeline.push_interleaved_f32(callback).unwrap();
        }
        pipeline.finalize().unwrap();
        let samples = WavReader::open(&path)
            .unwrap()
            .read_frames_f32_interleaved(0, usize::MAX)
            .unwrap();
        std::fs::remove_file(&path).unwrap();
        samples
    }

    #[test]
    fn a_surround_capture_is_written_as_its_stereo_downmix() {
        // FL FR FC LFE SL SR, with speech on the centre only.
        let samples = written(
            "downmix",
            float(48_000, 6),
            float(48_000, 2),
            &[&[0., 0., 1., 0., 0., 0.]],
        );
        let side = std::f32::consts::FRAC_1_SQRT_2 / (1. + std::f32::consts::SQRT_2);
        assert_eq!(samples.len(), 2);
        assert!(
            samples.iter().all(|s| (s - side).abs() < 1e-6),
            "{samples:?}"
        );
    }

    /// A quiet capture and a loud one are both written as loud as they were:
    /// a curve on the way to 16 bits would raise the quiet one.
    #[test]
    fn a_16_bit_wav_holds_the_capture_at_its_own_level() {
        let capture = [0.001, -0.01, 0.1, -0.25, 0.5, -0.9, 0.99];
        let samples = written(
            "pcm16-level",
            float(48_000, 1),
            pcm16(48_000, 1),
            &[&capture],
        );
        assert_eq!(samples.len(), capture.len());
        for (got, want) in samples.iter().zip(capture) {
            assert!((got - want).abs() < 2. * STEP, "{want} written as {got}");
        }
    }

    #[test]
    fn a_16_bit_wav_cuts_at_full_scale_what_exceeds_it() {
        let capture = [1., 1.5, 8., -1., -1.5, -8.];
        let samples = written(
            "pcm16-overs",
            float(48_000, 1),
            pcm16(48_000, 1),
            &[&capture],
        );
        assert_eq!(samples.len(), capture.len());
        for (got, want) in samples.iter().zip(capture) {
            let full_scale = want.signum();
            assert!((got - full_scale).abs() <= STEP, "{want} written as {got}");
        }
    }
}
