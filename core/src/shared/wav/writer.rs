use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::shared::audio::{AudioSpec, SampleFormat};

use super::error::{Result, WavError};
use super::header::{patch_sizes, validate_spec, write_header};

pub struct WavWriter {
    spec: AudioSpec,
    file: BufWriter<File>,
    data_bytes_written: u64,
    finalized: bool,
    last_data_flush: Instant,
    last_header_patch: Instant,
}

impl WavWriter {
    pub fn create(path: impl AsRef<Path>, spec: AudioSpec) -> Result<Self> {
        validate_spec(spec)?;
        let file = File::create(path)?;
        let mut file = BufWriter::new(file);

        write_header(&mut file, spec)?;

        Ok(Self {
            spec,
            file,
            data_bytes_written: 0,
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

        self.write_samples(bytemuck::cast_slice(samples))?;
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

        self.write_samples(bytemuck::cast_slice(samples))?;
        self.flush_if_needed()?;
        Ok(())
    }

    /// Counts the bytes before writing them, so the header never declares
    /// less than what is on disk because the count failed.
    fn write_samples(&mut self, bytes: &[u8]) -> Result<()> {
        self.data_bytes_written = u64::try_from(bytes.len())
            .ok()
            .and_then(|len| self.data_bytes_written.checked_add(len))
            .ok_or(WavError::FileTooLarge)?;
        self.file.write_all(bytes)?;
        Ok(())
    }

    /// Writes the current sizes into the header, once the buffered samples
    /// have reached the file, and flushes them.
    fn patch_header(&mut self) -> Result<()> {
        self.file.flush()?;
        let frames = self.data_bytes_written / u64::from(self.spec.bytes_per_frame().max(1));
        patch_sizes(self.file.get_mut(), self.data_bytes_written, frames)?;
        self.file.flush()?;
        Ok(())
    }

    pub fn finalize(mut self) -> Result<()> {
        self.finalize_in_place()?;
        Ok(())
    }

    fn finalize_in_place(&mut self) -> Result<()> {
        self.ensure_not_finalized()?;
        self.finalized = true;
        self.patch_header()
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
            self.patch_header()?;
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
