use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::shared::audio::{AudioSpec, SampleFormat};

use super::error::{Result, WavError};

pub struct WavReader {
    file: File,
    spec: AudioSpec,
    data_offset: u64,
    data_bytes: u32,
}

impl WavReader {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let mut file = File::open(path)?;

        let mut riff = [0u8; 4];
        file.read_exact(&mut riff)?;
        if &riff != b"RIFF" {
            return Err(WavError::InvalidWav("missing RIFF header"));
        }

        let _riff_size = read_u32_le(&mut file)?;

        let mut wave = [0u8; 4];
        file.read_exact(&mut wave)?;
        if &wave != b"WAVE" {
            return Err(WavError::InvalidWav("missing WAVE header"));
        }

        let file_len = file.metadata()?.len();
        if file_len < 12 {
            return Err(WavError::InvalidWav("file too small"));
        }
        if file_len > (u32::MAX as u64) + 8 {
            return Err(WavError::FileTooLarge);
        }

        let mut fmt: Option<FmtChunk> = None;
        let mut data_offset: Option<u64> = None;
        let mut data_bytes: Option<u32> = None;

        let mut pos: u64 = 12;
        while pos + 8 <= file_len {
            file.seek(SeekFrom::Start(pos))?;
            let mut id = [0u8; 4];
            file.read_exact(&mut id)?;
            let chunk_size = read_u32_le(&mut file)? as u64;
            let payload_pos = pos + 8;

            if payload_pos > file_len {
                return Err(WavError::InvalidWav("invalid chunk offset"));
            }

            if &id == b"fmt " {
                let fmt_chunk = read_fmt_chunk(&mut file, chunk_size)?;
                fmt = Some(fmt_chunk);
            } else if &id == b"data" {
                let on_disk = file_len - payload_pos;
                if left_unfinalized(&mut file, chunk_size, payload_pos, file_len)? {
                    // A capture that stopped without finalizing: its audio
                    // runs to the end of the file, whatever the header says.
                    data_offset = Some(payload_pos);
                    data_bytes = Some(u32::try_from(on_disk).map_err(|_| WavError::FileTooLarge)?);
                    break;
                }
                if chunk_size > u32::MAX as u64 {
                    return Err(WavError::FileTooLarge);
                }
                data_offset = Some(payload_pos);
                data_bytes = Some(chunk_size as u32);
            }

            let mut next = payload_pos.saturating_add(chunk_size);
            if (next & 1) == 1 {
                next = next.saturating_add(1);
            }
            if next <= pos {
                return Err(WavError::InvalidWav("invalid chunk layout"));
            }
            pos = next;
        }

        let fmt = fmt.ok_or(WavError::InvalidWav("missing fmt chunk"))?;
        let data_offset = data_offset.ok_or(WavError::DataChunkNotFound)?;
        let data_bytes = data_bytes.ok_or(WavError::DataChunkNotFound)?;

        let spec = AudioSpec {
            sample_rate_hz: fmt.sample_rate_hz,
            channels: fmt.channels,
            sample_format: fmt.sample_format,
        };
        // Whole frames only: an interrupted write can end mid-frame.
        let data_bytes = data_bytes - data_bytes % u32::from(spec.bytes_per_frame().max(1));

        Ok(Self {
            file,
            spec,
            data_offset,
            data_bytes,
        })
    }

    pub fn spec(&self) -> AudioSpec {
        self.spec
    }

    pub fn data_bytes(&self) -> u32 {
        self.data_bytes
    }

    pub fn total_frames(&self) -> u64 {
        let bytes_per_frame = self.spec.bytes_per_frame().max(1) as u64;
        (self.data_bytes as u64) / bytes_per_frame
    }

    pub fn read_frames_f32_interleaved(
        &mut self,
        start_frame: u64,
        frames: usize,
    ) -> Result<Vec<f32>> {
        let channels = self.spec.channels as usize;
        if channels == 0 {
            return Err(WavError::InvalidWav("channels must be > 0"));
        }

        let bytes_per_frame = self.spec.bytes_per_frame().max(1) as u64;
        let start_byte = start_frame.saturating_mul(bytes_per_frame);
        let frames_u64 = u64::try_from(frames).unwrap_or(u64::MAX);
        let bytes_to_read = frames_u64.saturating_mul(bytes_per_frame);
        if start_byte >= self.data_bytes as u64 {
            return Ok(Vec::new());
        }

        let available = (self.data_bytes as u64).saturating_sub(start_byte);
        let to_read = bytes_to_read.min(available);
        let to_read_usize = usize::try_from(to_read).map_err(|_| WavError::FileTooLarge)?;
        let offset = self.data_offset + start_byte;

        self.file.seek(SeekFrom::Start(offset))?;
        let mut raw = vec![0u8; to_read_usize];
        self.file.read_exact(&mut raw)?;

        decode_samples_f32_interleaved(&raw, self.spec)
    }

    pub fn read_all_f32_interleaved(&mut self) -> Result<Vec<f32>> {
        let frames = usize::try_from(self.total_frames()).map_err(|_| WavError::FileTooLarge)?;
        self.read_frames_f32_interleaved(0, frames)
    }
}

#[derive(Debug, Clone, Copy)]
struct FmtChunk {
    sample_format: SampleFormat,
    channels: u16,
    sample_rate_hz: u32,
}

fn read_fmt_chunk(file: &mut File, chunk_size: u64) -> Result<FmtChunk> {
    if chunk_size < 16 {
        return Err(WavError::InvalidWav("fmt chunk too small"));
    }

    let audio_format_tag = read_u16_le(file)?;
    let channels = read_u16_le(file)?;
    let sample_rate_hz = read_u32_le(file)?;
    let _byte_rate = read_u32_le(file)?;
    let _block_align = read_u16_le(file)?;
    let bits_per_sample = read_u16_le(file)?;

    let sample_format = match (audio_format_tag, bits_per_sample) {
        (0x0001, 16) => SampleFormat::Pcm16,
        (0x0003, 32) => SampleFormat::Float32,
        _ => {
            return Err(WavError::InvalidWav(
                "unsupported WAV format (expected PCM16 or float32)",
            ));
        }
    };

    if channels == 0 {
        return Err(WavError::InvalidWav("channels must be > 0"));
    }
    if sample_rate_hz == 0 {
        return Err(WavError::InvalidWav("sample_rate_hz must be > 0"));
    }

    // Best-effort: skip any extra fmt payload.
    if chunk_size > 16 {
        let extra = chunk_size - 16;
        file.seek(SeekFrom::Current(i64::try_from(extra).unwrap_or(i64::MAX)))?;
    }

    Ok(FmtChunk {
        sample_format,
        channels,
        sample_rate_hz,
    })
}

fn decode_samples_f32_interleaved(raw: &[u8], spec: AudioSpec) -> Result<Vec<f32>> {
    let bytes_per_sample = (spec.bits_per_sample() / 8) as usize;
    if bytes_per_sample == 0 {
        return Err(WavError::InvalidWav("invalid bits per sample"));
    }

    if !raw.len().is_multiple_of(bytes_per_sample) {
        return Err(WavError::InvalidWav("data size is not sample-aligned"));
    }

    let mut out = Vec::with_capacity(raw.len() / bytes_per_sample);
    match spec.sample_format {
        SampleFormat::Pcm16 => {
            if bytes_per_sample != 2 {
                return Err(WavError::InvalidWav("invalid pcm16 sample size"));
            }
            for chunk in raw.as_chunks::<2>().0 {
                let v = i16::from_le_bytes([chunk[0], chunk[1]]);
                out.push((v as f32) / 32768.0);
            }
        }
        SampleFormat::Float32 => {
            if bytes_per_sample != 4 {
                return Err(WavError::InvalidWav("invalid f32 sample size"));
            }
            for chunk in raw.as_chunks::<4>().0 {
                let v = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                out.push(if v.is_finite() {
                    v.clamp(-1.0, 1.0)
                } else {
                    0.0
                });
            }
        }
    }
    Ok(out)
}

fn read_u16_le(file: &mut File) -> Result<u16> {
    let mut buf = [0u8; 2];
    file.read_exact(&mut buf)?;
    Ok(u16::from_le_bytes(buf))
}

fn read_u32_le(file: &mut File) -> Result<u32> {
    let mut buf = [0u8; 4];
    file.read_exact(&mut buf)?;
    Ok(u32::from_le_bytes(buf))
}

/// Whether the data chunk's size is the one a capture leaves when it stops
/// before finalizing the file: still 0, past the end of the file, or short of
/// audio that runs to the end of the file with no chunk after it. The writer
/// patches the size only now and then, and the data chunk is always its last.
fn left_unfinalized(
    file: &mut File,
    declared: u64,
    payload_pos: u64,
    file_len: u64,
) -> Result<bool> {
    let on_disk = file_len - payload_pos;
    if declared == 0 || declared > on_disk {
        return Ok(on_disk > 0);
    }
    let end = payload_pos + declared + (declared & 1);
    if end + 8 > file_len {
        return Ok(false);
    }
    file.seek(SeekFrom::Start(end))?;
    let mut id = [0u8; 4];
    file.read_exact(&mut id)?;
    let size = read_u32_le(file)? as u64;
    let a_chunk_follows =
        id.iter().all(|b| b.is_ascii_alphanumeric() || *b == b' ') && end + 8 + size <= file_len;
    Ok(!a_chunk_follows)
}
