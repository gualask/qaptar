use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::shared::audio::{AudioSpec, SampleFormat};

use super::error::{Result, WavError};
use super::header::sample_format_of;

pub struct WavReader {
    file: File,
    spec: AudioSpec,
    data_offset: u64,
    data_bytes: u64,
}

impl WavReader {
    /// Opens a RIFF WAV, or an RF64 or BW64 one (EBU Tech 3306, ITU-R
    /// BS.2088), whose `ds64` chunk holds the sizes past 4 GiB.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let mut file = File::open(path)?;
        let sizes_in_ds64 = read_form(&mut file)?;
        let file_len = file.metadata()?.len();

        let mut ds64_data_bytes: Option<u64> = None;
        let mut fmt: Option<FmtChunk> = None;
        let mut data: Option<DataChunk> = None;

        let mut pos: u64 = 12;
        while pos + 8 <= file_len {
            file.seek(SeekFrom::Start(pos))?;
            let mut id = [0u8; 4];
            file.read_exact(&mut id)?;
            let declared = u64::from(read_u32_le(&mut file)?);
            let payload_pos = pos + 8;

            let chunk_size = match &id {
                b"ds64" if sizes_in_ds64 => {
                    ds64_data_bytes = Some(read_ds64_data_bytes(&mut file, declared)?);
                    declared
                }
                b"fmt " => {
                    fmt = Some(read_fmt_chunk(&mut file, declared)?);
                    declared
                }
                b"data" => {
                    let size = data_size(declared, sizes_in_ds64, ds64_data_bytes)?;
                    let chunk = read_data_chunk(&mut file, size, payload_pos, file_len)?;
                    data = Some(chunk);
                    chunk.bytes
                }
                _ => declared,
            };
            if data.is_some_and(|data| data.runs_to_end) {
                break;
            }
            pos = next_chunk_pos(pos, payload_pos, chunk_size)?;
        }

        let fmt = fmt.ok_or(WavError::InvalidWav("missing fmt chunk"))?;
        let data = data.ok_or(WavError::DataChunkNotFound)?;
        let spec = AudioSpec {
            sample_rate_hz: fmt.sample_rate_hz,
            channels: fmt.channels,
            sample_format: fmt.sample_format,
        };
        // Whole frames only: an interrupted write can end mid-frame.
        let data_bytes = data.bytes - data.bytes % u64::from(spec.bytes_per_frame().max(1));

        Ok(Self {
            file,
            spec,
            data_offset: data.offset,
            data_bytes,
        })
    }

    pub fn spec(&self) -> AudioSpec {
        self.spec
    }

    pub fn total_frames(&self) -> u64 {
        let bytes_per_frame = self.spec.bytes_per_frame().max(1) as u64;
        self.data_bytes / bytes_per_frame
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
        if start_byte >= self.data_bytes {
            return Ok(Vec::new());
        }

        let available = self.data_bytes.saturating_sub(start_byte);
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

/// Reads `RIFF`, `RF64` or `BW64`, its size and `WAVE`; whether the sizes
/// are in a `ds64` chunk.
fn read_form(file: &mut File) -> Result<bool> {
    let mut form = [0u8; 4];
    file.read_exact(&mut form)?;
    let sizes_in_ds64 = match &form {
        b"RIFF" => false,
        b"RF64" | b"BW64" => true,
        _ => return Err(WavError::InvalidWav("missing RIFF header")),
    };
    let _riff_size = read_u32_le(file)?;
    let mut wave = [0u8; 4];
    file.read_exact(&mut wave)?;
    if &wave != b"WAVE" {
        return Err(WavError::InvalidWav("missing WAVE header"));
    }
    Ok(sizes_in_ds64)
}

/// Where the next chunk starts: chunks are padded to an even size.
fn next_chunk_pos(pos: u64, payload_pos: u64, chunk_size: u64) -> Result<u64> {
    let mut next = payload_pos.saturating_add(chunk_size);
    if (next & 1) == 1 {
        next = next.saturating_add(1);
    }
    if next <= pos {
        return Err(WavError::InvalidWav("invalid chunk layout"));
    }
    Ok(next)
}

/// The data chunk's size: past 4 GiB its 32-bit field holds `u32::MAX` and
/// the size is in the `ds64` chunk.
fn data_size(declared: u64, sizes_in_ds64: bool, ds64_data_bytes: Option<u64>) -> Result<u64> {
    if !sizes_in_ds64 || declared != u64::from(u32::MAX) {
        return Ok(declared);
    }
    ds64_data_bytes.ok_or(WavError::InvalidWav("RF64 without a ds64 chunk"))
}

#[derive(Debug, Clone, Copy)]
struct DataChunk {
    offset: u64,
    bytes: u64,
    /// The capture stopped without finalizing: its audio runs to the end of
    /// the file, whatever the header says.
    runs_to_end: bool,
}

/// The audio of a data chunk at `payload_pos` that declares `declared` bytes.
fn read_data_chunk(
    file: &mut File,
    declared: u64,
    payload_pos: u64,
    file_len: u64,
) -> Result<DataChunk> {
    let runs_to_end = left_unfinalized(file, declared, payload_pos, file_len)?;
    Ok(DataChunk {
        offset: payload_pos,
        bytes: if runs_to_end {
            file_len - payload_pos
        } else {
            declared
        },
        runs_to_end,
    })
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

    let sample_format = sample_format_of(audio_format_tag, bits_per_sample).ok_or(
        WavError::InvalidWav("unsupported WAV format (expected PCM16 or float32)"),
    )?;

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
    let bytes_per_sample = usize::from(spec.bits_per_sample() / 8);
    if bytes_per_sample == 0 {
        return Err(WavError::InvalidWav("invalid bits per sample"));
    }
    if !raw.len().is_multiple_of(bytes_per_sample) {
        return Err(WavError::InvalidWav("data size is not sample-aligned"));
    }

    Ok(match spec.sample_format {
        SampleFormat::Pcm16 => raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|bytes| f32::from(i16::from_le_bytes(*bytes)) / 32768.0)
            .collect(),
        SampleFormat::Float32 => raw
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| full_scale(f32::from_le_bytes(*bytes)))
            .collect(),
    })
}

/// A float sample kept within full scale; NaN and infinities become silence.
fn full_scale(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// The data size a `ds64` chunk holds: it follows the 64-bit RIFF size.
fn read_ds64_data_bytes(file: &mut File, chunk_size: u64) -> Result<u64> {
    if chunk_size < 24 {
        return Err(WavError::InvalidWav("ds64 chunk too small"));
    }
    let _riff_size = read_u64_le(file)?;
    read_u64_le(file)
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

fn read_u64_le(file: &mut File) -> Result<u64> {
    let mut buf = [0u8; 8];
    file.read_exact(&mut buf)?;
    Ok(u64::from_le_bytes(buf))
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
        // Too few bytes for a chunk header: what follows is audio.
        return Ok(end < file_len);
    }
    file.seek(SeekFrom::Start(end))?;
    let mut id = [0u8; 4];
    file.read_exact(&mut id)?;
    let size = read_u32_le(file)? as u64;
    let a_chunk_follows =
        id.iter().all(|b| b.is_ascii_alphanumeric() || *b == b' ') && end + 8 + size <= file_len;
    Ok(!a_chunk_follows)
}
