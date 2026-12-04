use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::shared::audio::{AudioSpec, SampleFormat};

use super::error::{Result, WavError};
use super::header::{patch_sizes, validate_spec, write_header_placeholder};

pub struct WavWriter {
    spec: AudioSpec,
    file: BufWriter<File>,
    data_bytes_written: u32,
    data_size_pos: u64,
    finalized: bool,
    last_data_flush: Instant,
    last_header_patch: Instant,
}

impl WavWriter {
    pub fn create(path: impl AsRef<Path>, spec: AudioSpec) -> Result<Self> {
        validate_spec(spec)?;
        let file = File::create(path)?;
        let mut file = BufWriter::new(file);

        let data_size_pos = write_header_placeholder(&mut file, spec)?;

        Ok(Self {
            spec,
            file,
            data_bytes_written: 0,
            data_size_pos,
            finalized: false,
            last_data_flush: Instant::now(),
            last_header_patch: Instant::now(),
        })
    }

    pub fn spec(&self) -> AudioSpec {
        self.spec
    }

    pub fn write_pcm16_interleaved(&mut self, samples: &[i16]) -> Result<()> {
        self.ensure_not_finalized()?;
        if self.spec.sample_format != SampleFormat::Pcm16 {
            return Err(WavError::WrongSampleFormat {
                expected: self.spec.sample_format,
                got: SampleFormat::Pcm16,
            });
        }

        let bytes_to_write = samples
            .len()
            .checked_mul(2)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(WavError::InvalidSpec("data too large"))?;

        self.file.write_all(bytemuck_i16_as_u8(samples))?;
        self.data_bytes_written = self
            .data_bytes_written
            .checked_add(bytes_to_write)
            .ok_or(WavError::InvalidSpec("data too large"))?;
        self.flush_if_needed()?;
        Ok(())
    }

    pub fn write_f32_interleaved(&mut self, samples: &[f32]) -> Result<()> {
        self.ensure_not_finalized()?;
        if self.spec.sample_format != SampleFormat::Float32 {
            return Err(WavError::WrongSampleFormat {
                expected: self.spec.sample_format,
                got: SampleFormat::Float32,
            });
        }

        let bytes_to_write = samples
            .len()
            .checked_mul(4)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(WavError::InvalidSpec("data too large"))?;

        self.file.write_all(bytemuck_f32_as_u8(samples))?;
        self.data_bytes_written = self
            .data_bytes_written
            .checked_add(bytes_to_write)
            .ok_or(WavError::InvalidSpec("data too large"))?;
        self.flush_if_needed()?;
        Ok(())
    }

    pub fn finalize(mut self) -> Result<()> {
        self.finalize_in_place()?;
        Ok(())
    }

    fn finalize_in_place(&mut self) -> Result<()> {
        self.ensure_not_finalized()?;
        self.finalized = true;

        self.file.flush()?;

        let file = self.file.get_mut();
        patch_sizes(file, self.data_size_pos, self.data_bytes_written)?;
        file.flush()?;
        Ok(())
    }

    fn ensure_not_finalized(&self) -> Result<()> {
        if self.finalized {
            return Err(WavError::AlreadyFinalized);
        }
        Ok(())
    }

    fn flush_if_needed(&mut self) -> Result<()> {
        // Keep the on-disk file size reasonably up-to-date (useful for user feedback in Explorer)
        // and reduce data loss in case of unexpected termination.
        const DATA_FLUSH_INTERVAL: Duration = Duration::from_secs(1);
        const HEADER_PATCH_INTERVAL: Duration = Duration::from_secs(20);

        let now = Instant::now();

        if self.last_data_flush.elapsed() >= DATA_FLUSH_INTERVAL {
            self.file.flush()?;
            self.last_data_flush = now;
        }

        if self.last_header_patch.elapsed() >= HEADER_PATCH_INTERVAL {
            // Patch sizes in the header so the file is closer to valid if we crash/are killed.
            // Do this much less frequently than regular data flushing to avoid disrupting
            // sequential writes.
            self.file.flush()?;
            let end = self.file.seek(SeekFrom::End(0))?;
            patch_sizes(&mut self.file, self.data_size_pos, self.data_bytes_written)?;
            self.file.seek(SeekFrom::Start(end))?;
            self.file.flush()?;
            self.last_header_patch = now;
            self.last_data_flush = now;
        }
        Ok(())
    }
}

impl Drop for WavWriter {
    fn drop(&mut self) {
        if self.finalized {
            return;
        }
        let _ = self.finalize_in_place();
    }
}

fn bytemuck_i16_as_u8(values: &[i16]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(values.as_ptr() as *const u8, values.len() * 2) }
}

fn bytemuck_f32_as_u8(values: &[f32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(values.as_ptr() as *const u8, values.len() * 4) }
}
