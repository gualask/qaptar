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
}
