use crate::shared::audio::AudioSpec;

mod channel;
mod resample;

pub struct F32Processor {
    in_spec: AudioSpec,
    out_spec: AudioSpec,
    resampler: Option<rubato::Async<f32>>,
    pending: Vec<f32>,
    pending_read: usize,
    tmp_interleaved: Vec<f32>,
    tmp_chan: Vec<f32>,
}

impl F32Processor {
    pub fn create(in_spec: AudioSpec, out_spec: AudioSpec) -> Result<Self, String> {
        if in_spec.channels == 0 || out_spec.channels == 0 {
            return Err("invalid channel count".to_string());
        }

        let resampler = resample::create_resampler(in_spec, out_spec)?;

        Ok(Self {
            in_spec,
            out_spec,
            resampler,
            pending: Vec::new(),
            pending_read: 0,
            tmp_interleaved: Vec::new(),
            tmp_chan: Vec::new(),
        })
    }

    pub fn push(
        &mut self,
        input_interleaved_f32: &[f32],
        out: &mut Vec<f32>,
    ) -> Result<(), String> {
        let in_channels = self.in_spec.channels as usize;
        let out_channels = self.out_spec.channels as usize;
        if !input_interleaved_f32.len().is_multiple_of(in_channels) {
            return Err("input buffer is not aligned to whole frames".to_string());
        }

        let frames = input_interleaved_f32.len() / in_channels;

        if self.resampler.is_none() {
            if in_channels == out_channels {
                out.extend_from_slice(input_interleaved_f32);
                return Ok(());
            }

            self.tmp_chan.clear();
            self.tmp_chan.reserve(frames.saturating_mul(out_channels));
            channel::channel_convert_interleaved(
                input_interleaved_f32,
                in_channels,
                out_channels,
                &mut self.tmp_chan,
            )?;
            out.extend_from_slice(&self.tmp_chan);
            return Ok(());
        }

        self.pending.reserve(frames.saturating_mul(out_channels));
        if in_channels == out_channels {
            self.pending.extend_from_slice(input_interleaved_f32);
        } else {
            self.tmp_chan.clear();
            channel::channel_convert_interleaved(
                input_interleaved_f32,
                in_channels,
                out_channels,
                &mut self.tmp_chan,
            )?;
            self.pending.extend_from_slice(&self.tmp_chan);
        }

        resample::process_pending(self, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::audio::SampleFormat;

    #[test]
    fn push_rejects_misaligned_input() {
        let in_spec = AudioSpec {
            sample_rate_hz: 48_000,
            channels: 2,
            sample_format: SampleFormat::Float32,
        };
        let out_spec = in_spec;
        let mut p = F32Processor::create(in_spec, out_spec).unwrap();

        let input = [0.0f32; 3];
        let mut out = Vec::<f32>::new();
        assert!(p.push(&input, &mut out).is_err());
    }

    /// A 1 kHz tone through the streaming resampler, 48 kHz to 16 kHz in
    /// capture-sized callbacks, keeps its level and its pitch: what the
    /// recording writes when the device rate differs from the WAV's.
    #[test]
    fn streaming_resample_keeps_a_tones_level_and_pitch() {
        let spec = |sample_rate_hz| AudioSpec {
            sample_rate_hz,
            channels: 1,
            sample_format: SampleFormat::Float32,
        };
        let mut p = F32Processor::create(spec(48_000), spec(16_000)).unwrap();
        let tone: Vec<f32> = (0..48_000)
            .map(|n| 0.5 * (std::f32::consts::TAU * 1_000. * n as f32 / 48_000.).sin())
            .collect();
        let mut out = Vec::new();
        for callback in tone.chunks(480) {
            p.push(callback, &mut out).unwrap();
        }

        // The resampler holds back less than one chunk of its input.
        assert!(
            (15_000..=16_000).contains(&out.len()),
            "{} frames",
            out.len()
        );
        // Away from the start, where the filter fills, the tone is intact.
        let steady = &out[400..out.len() - 100];
        let rms = (steady.iter().map(|s| s * s).sum::<f32>() / steady.len() as f32).sqrt();
        assert!((rms - 0.5 / 2f32.sqrt()).abs() < 0.005, "rms {rms}");
        let peak = steady.iter().fold(0f32, |peak, s| peak.max(s.abs()));
        assert!(peak < 0.51, "peak {peak}");
        let crossings = steady
            .windows(2)
            .filter(|pair| (pair[0] < 0.) != (pair[1] < 0.))
            .count();
        let expected = steady.len() as f32 * 2. * 1_000. / 16_000.;
        assert!(
            (crossings as f32 - expected).abs() < expected * 0.01,
            "{crossings} crossings"
        );
    }
}
