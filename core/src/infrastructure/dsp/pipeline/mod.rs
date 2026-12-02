use std::path::Path;

use crate::domain::dsp::{seed_from_time, TpdfDither};
use crate::domain::{AudioSpec, SampleFormat};
use crate::infrastructure::formats::wav::WavWriter;

mod mapping;
mod output;
mod resample;

pub struct AudioPipeline {
    in_spec: AudioSpec,
    out_spec: AudioSpec,
    writer: WavWriter,
    resampler: Option<rubato::Async<f32>>,
    dither: Option<TpdfDither>,
    pending: Vec<f32>,
    pending_read: usize,
    tmp_interleaved: Vec<f32>,
    tmp_pcm16: Vec<i16>,
}

impl AudioPipeline {
    pub fn create(path: &Path, in_spec: AudioSpec, out_spec: AudioSpec) -> Result<Self, String> {
        let dither = match out_spec.sample_format {
            SampleFormat::Pcm16 => Some(TpdfDither::new(seed_from_time())),
            SampleFormat::Float32 => None,
        };

        // Create the resampler before the writer so a resampler failure doesn't
        // leave an empty WAV file on disk.
        let resampler = resample::create_resampler(in_spec, out_spec)?;

        let writer =
            WavWriter::create(path, out_spec).map_err(|e| format!("wav create failed: {e:?}"))?;

        Ok(Self {
            in_spec,
            out_spec,
            writer,
            resampler,
            dither,
            pending: Vec::new(),
            pending_read: 0,
            tmp_interleaved: Vec::new(),
            tmp_pcm16: Vec::new(),
        })
    }

    pub fn push_silence_frames(&mut self, frames: usize) -> Result<(), String> {
        let out_channels = self.out_spec.channels as usize;
        if out_channels == 0 {
            return Err("invalid channel count".to_string());
        }

        if self.resampler.is_none() {
            self.tmp_interleaved.clear();
            self.tmp_interleaved
                .resize(frames.saturating_mul(out_channels), 0.0);
            return output::write_output_f32_interleaved(
                &mut self.writer,
                self.out_spec,
                &mut self.tmp_pcm16,
                &mut self.dither,
                &self.tmp_interleaved,
            );
        }

        self.pending.extend(std::iter::repeat_n(
            0.0,
            frames.saturating_mul(out_channels),
        ));
        resample::process_pending_resample(self)
    }

    pub fn push_interleaved_f32(&mut self, input: &[f32]) -> Result<(), String> {
        let in_channels = self.in_spec.channels as usize;
        let out_channels = self.out_spec.channels as usize;
        if in_channels == 0 || out_channels == 0 {
            return Err("invalid channel count".to_string());
        }
        if !input.len().is_multiple_of(in_channels) {
            return Err("input buffer is not aligned to whole frames".to_string());
        }

        if self.resampler.is_none() {
            self.tmp_interleaved.clear();
            mapping::append_channel_mapped_interleaved(
                &mut self.tmp_interleaved,
                input,
                in_channels,
                out_channels,
            );
            return output::write_output_f32_interleaved(
                &mut self.writer,
                self.out_spec,
                &mut self.tmp_pcm16,
                &mut self.dither,
                &self.tmp_interleaved,
            );
        }

        mapping::append_channel_mapped_interleaved(
            &mut self.pending,
            input,
            in_channels,
            out_channels,
        );
        resample::process_pending_resample(self)
    }

    pub fn finalize(mut self) -> Result<(), String> {
        if self.resampler.is_some() {
            resample::flush_pending_resample(&mut self)?;
        }
        self.writer
            .finalize()
            .map_err(|e| format!("wav finalize failed: {e:?}"))?;
        Ok(())
    }
}
