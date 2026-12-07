//! Converts a stream's interleaved float frames to another rate and channel
//! count, one block at a time, as they arrive.

use rubato::Resampler;
use rubato::audioadapter_buffers::direct::InterleavedSlice;

use super::channel_map;
use super::resampler::{RESAMPLER_CHUNK_IN_FRAMES, create_optional_f32_resampler};
use crate::shared::audio::AudioSpec;

pub struct FrameConverter {
    in_channels: usize,
    out_channels: usize,
    /// `None` when the rates match: channels are mapped and passed on.
    resampler: Option<rubato::Async<f32>>,
    /// Mapped frames waiting for a whole resampler chunk, from `pending_read`.
    pending: Vec<f32>,
    pending_read: usize,
    resampled: Vec<f32>,
}

impl FrameConverter {
    pub fn create(in_spec: AudioSpec, out_spec: AudioSpec) -> Result<Self, String> {
        if in_spec.channels == 0 || out_spec.channels == 0 {
            return Err("invalid channel count".to_string());
        }
        Ok(Self {
            in_channels: in_spec.channels.into(),
            out_channels: out_spec.channels.into(),
            resampler: create_optional_f32_resampler(in_spec, out_spec)?,
            pending: Vec::new(),
            pending_read: 0,
            resampled: Vec::new(),
        })
    }

    /// Appends to `out` the converted frames of `input` that are ready; the
    /// resampler holds back less than one chunk until the next call.
    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) -> Result<(), String> {
        if !input.len().is_multiple_of(self.in_channels) {
            return Err("input buffer is not aligned to whole frames".to_string());
        }
        if self.resampler.is_none() {
            channel_map::append_mapped(out, input, self.in_channels, self.out_channels);
            return Ok(());
        }
        channel_map::append_mapped(
            &mut self.pending,
            input,
            self.in_channels,
            self.out_channels,
        );
        self.resample_pending(out)
    }

    /// Appends to `out` what the resampler still holds, padded with silence
    /// to a whole chunk: the end of the stream.
    pub fn flush(&mut self, out: &mut Vec<f32>) -> Result<(), String> {
        let Some(resampler) = self.resampler.as_ref() else {
            return Ok(());
        };
        let available_frames = (self.pending.len() - self.pending_read) / self.out_channels;
        if available_frames == 0 {
            return Ok(());
        }
        let missing_frames = resampler
            .input_frames_next()
            .saturating_sub(available_frames);
        self.pending
            .extend(std::iter::repeat_n(0.0, missing_frames * self.out_channels));
        self.resample_pending(out)
    }

    fn resample_pending(&mut self, out: &mut Vec<f32>) -> Result<(), String> {
        let Some(resampler) = self.resampler.as_mut() else {
            return Ok(());
        };
        let channels = self.out_channels;
        loop {
            let input_frames = resampler.input_frames_next();
            let output_frames = resampler.output_frames_next();
            let start = self.pending_read;
            if (self.pending.len() - start) / channels < input_frames {
                break;
            }
            let chunk = &self.pending[start..start + input_frames * channels];

            self.resampled.clear();
            self.resampled.resize(output_frames * channels, 0.0);
            let input = InterleavedSlice::new(chunk, channels, input_frames)
                .map_err(|e| format!("resampler input: {e}"))?;
            let mut output =
                InterleavedSlice::new_mut(&mut self.resampled, channels, output_frames)
                    .map_err(|e| format!("resampler output: {e}"))?;
            let (consumed_frames, produced_frames) = resampler
                .process_into_buffer(&input, &mut output, None)
                .map_err(|e| format!("resampler process failed: {e:?}"))?;

            out.extend_from_slice(&self.resampled[..produced_frames * channels]);
            self.pending_read = start + consumed_frames * channels;
        }

        // Drop the consumed head now and then, not on every chunk.
        if self.pending_read >= RESAMPLER_CHUNK_IN_FRAMES * 32 {
            self.pending.drain(..self.pending_read);
            self.pending_read = 0;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::audio::SampleFormat;

    fn float(sample_rate_hz: u32, channels: u16) -> AudioSpec {
        AudioSpec {
            sample_rate_hz,
            channels,
            sample_format: SampleFormat::Float32,
        }
    }

    #[test]
    fn a_misaligned_callback_is_refused() {
        let mut converter = FrameConverter::create(float(48_000, 2), float(48_000, 2)).unwrap();
        assert!(converter.push(&[0.; 3], &mut Vec::new()).is_err());
    }

    #[test]
    fn a_four_channel_microphone_becomes_stereo() {
        let mut converter = FrameConverter::create(float(48_000, 4), float(48_000, 2)).unwrap();
        let mut out = Vec::new();
        converter.push(&[0.4, 0.2, 0.4, 0.2], &mut out).unwrap();
        assert_eq!(out.len(), 2);
        assert!(
            (out[0] - 0.4).abs() < 1e-6 && (out[1] - 0.2).abs() < 1e-6,
            "{out:?}"
        );
    }

    /// A 1 kHz tone through the streaming resampler, 48 kHz to 16 kHz in
    /// capture-sized callbacks, keeps its level and its pitch: what the
    /// recording writes when the device rate differs from the WAV's.
    #[test]
    fn streaming_resample_keeps_a_tones_level_and_pitch() {
        let mut converter = FrameConverter::create(float(48_000, 1), float(16_000, 1)).unwrap();
        let tone: Vec<f32> = (0..48_000)
            .map(|n| 0.5 * (std::f32::consts::TAU * 1_000. * n as f32 / 48_000.).sin())
            .collect();
        let mut out = Vec::new();
        for callback in tone.chunks(480) {
            converter.push(callback, &mut out).unwrap();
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

    #[test]
    fn the_flush_releases_what_the_resampler_held() {
        let mut converter = FrameConverter::create(float(48_000, 1), float(16_000, 1)).unwrap();
        let mut out = Vec::new();
        converter.push(&[0.25; 480], &mut out).unwrap();
        assert!(out.is_empty());
        converter.flush(&mut out).unwrap();
        assert!(!out.is_empty());
    }
}
