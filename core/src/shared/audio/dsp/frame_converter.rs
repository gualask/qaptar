//! Converts interleaved float frames to another rate and channel count, one
//! block at a time, as they arrive: a live stream, or a whole clip read in
//! blocks.

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Indexing, Resampler};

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
    /// Output frames still to drop: a clip's share of the resampler's
    /// startup delay; none for a live stream.
    delay_left: usize,
    frames_in: u64,
    frames_out: u64,
}

impl FrameConverter {
    /// For a live stream: the output keeps the resampler's startup delay, and
    /// `flush` ends it.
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
            delay_left: 0,
            frames_in: 0,
            frames_out: 0,
        })
    }

    /// For a whole clip read in blocks, and ended by `finish`: the output is
    /// what rubato's `process_all` gives for the clip in one pass, without the
    /// startup delay and `clip_output_frames` long.
    pub fn create_for_clip(in_spec: AudioSpec, out_spec: AudioSpec) -> Result<Self, String> {
        let mut converter = Self::create(in_spec, out_spec)?;
        converter.delay_left = converter
            .resampler
            .as_ref()
            .map_or(0, |resampler| resampler.output_delay());
        Ok(converter)
    }

    /// The frames a clip of `input_frames` frames becomes.
    pub fn clip_output_frames(&self, input_frames: u64) -> u64 {
        match self.resampler.as_ref() {
            None => input_frames,
            Some(resampler) => (resampler.resample_ratio() * input_frames as f64).ceil() as u64,
        }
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
        self.frames_in += (input.len() / self.in_channels) as u64;
        channel_map::append_mapped(
            &mut self.pending,
            input,
            self.in_channels,
            self.out_channels,
        );
        self.resample_pending(out)
    }

    /// Ends a live stream: appends to `out` what the resampler still holds,
    /// padded with silence to a whole chunk.
    pub fn flush(&mut self, out: &mut Vec<f32>) -> Result<(), String> {
        let Some(resampler) = self.resampler.as_ref() else {
            return Ok(());
        };
        let available_frames = self.pending_frames();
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

    /// Ends a clip as `process_all` does: the last partial chunk, then
    /// silence until the delayed tail is out, cut to `clip_output_frames`.
    pub fn finish(&mut self, out: &mut Vec<f32>) -> Result<(), String> {
        if self.resampler.is_none() {
            return Ok(());
        }
        let expected = self.clip_output_frames(self.frames_in);
        let last = self.pending_frames();
        if last > 0 {
            self.resample_chunk(last, Some(last), out)?;
        }
        while self.frames_out < expected {
            self.resample_chunk(0, Some(0), out)?;
        }
        let extra = (self.frames_out - expected) as usize * self.out_channels;
        out.truncate(out.len() - extra);
        self.frames_out = expected;
        Ok(())
    }

    fn pending_frames(&self) -> usize {
        (self.pending.len() - self.pending_read) / self.out_channels
    }

    fn resample_pending(&mut self, out: &mut Vec<f32>) -> Result<(), String> {
        while let Some(chunk) = self.resampler.as_ref().map(|r| r.input_frames_next())
            && self.pending_frames() >= chunk
        {
            self.resample_chunk(chunk, None, out)?;
        }
        // Drop the consumed head now and then, not on every chunk.
        if self.pending_read >= RESAMPLER_CHUNK_IN_FRAMES * 32 {
            self.pending.drain(..self.pending_read);
            self.pending_read = 0;
        }
        Ok(())
    }

    /// Resamples the next `frames` pending frames, as a whole chunk, or with
    /// `partial` set, padded with silence to one; appends the output that
    /// follows the startup delay still to drop.
    fn resample_chunk(
        &mut self,
        frames: usize,
        partial: Option<usize>,
        out: &mut Vec<f32>,
    ) -> Result<(), String> {
        let Some(resampler) = self.resampler.as_mut() else {
            return Ok(());
        };
        let channels = self.out_channels;
        let start = self.pending_read;
        let chunk = &self.pending[start..start + frames * channels];
        let output_frames = resampler.output_frames_max();
        self.resampled.resize(output_frames * channels, 0.0);

        let input = InterleavedSlice::new(chunk, channels, frames)
            .map_err(|e| format!("resampler input: {e}"))?;
        let mut output = InterleavedSlice::new_mut(&mut self.resampled, channels, output_frames)
            .map_err(|e| format!("resampler output: {e}"))?;
        let indexing = Indexing {
            input_offset: 0,
            output_offset: 0,
            active_channels_mask: None,
            partial_len: partial,
        };
        let (_, produced) = resampler
            .process_into_buffer(&input, &mut output, Some(&indexing))
            .map_err(|e| format!("resampler process failed: {e:?}"))?;

        let dropped = self.delay_left.min(produced);
        self.delay_left -= dropped;
        self.frames_out += (produced - dropped) as u64;
        out.extend_from_slice(&self.resampled[dropped * channels..produced * channels]);
        self.pending_read = start + frames * channels;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::audio::SampleFormat;
    use rubato::audioadapter_buffers::direct::InterleavedSlice;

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

    /// The whole clip downmixed and resampled in one pass.
    fn in_one_pass(in_spec: AudioSpec, out_spec: AudioSpec, interleaved: &[f32]) -> Vec<f32> {
        let mut mapped = Vec::new();
        let (in_channels, out_channels) = (in_spec.channels.into(), out_spec.channels.into());
        channel_map::append_mapped(&mut mapped, interleaved, in_channels, out_channels);
        let frames = mapped.len() / out_channels;
        let mut resampler = create_optional_f32_resampler(in_spec, out_spec)
            .unwrap()
            .unwrap();
        let input = InterleavedSlice::new(&mapped, out_channels, frames).unwrap();
        resampler
            .process_all(&input, frames, None)
            .unwrap()
            .take_data()
    }

    /// Pushed in blocks that never line up with the resampler's chunks, a
    /// clip comes out as the one-pass conversion, sample for sample, whether
    /// it is longer or shorter than a chunk, or empty.
    #[test]
    fn a_clip_converted_in_blocks_is_the_one_pass_conversion() {
        for (rate, channels, frames) in [
            (48_000, 2, 120_000),
            (44_100, 1, 57_330),
            (48_000, 2, 3_072),
            (22_050, 1, 500),
            (48_000, 2, 0),
        ] {
            let (in_spec, out_spec) = (float(rate, channels), float(16_000, 1));
            let interleaved: Vec<f32> = (0..frames)
                .map(|n| 0.5 * (std::f32::consts::TAU * 440. * n as f32 / rate as f32).sin())
                .flat_map(|sample| std::iter::repeat_n(sample, channels.into()))
                .collect();

            let mut converter = FrameConverter::create_for_clip(in_spec, out_spec).unwrap();
            let mut out = Vec::new();
            for block in interleaved.chunks(777 * usize::from(channels)) {
                converter.push(block, &mut out).unwrap();
            }
            converter.finish(&mut out).unwrap();

            assert_eq!(
                out.len() as u64,
                converter.clip_output_frames(frames as u64),
                "{rate} Hz, {channels} channels, {frames} frames"
            );
            assert_eq!(
                out,
                in_one_pass(in_spec, out_spec, &interleaved),
                "{rate} Hz, {channels} channels, {frames} frames"
            );
        }
    }
}
