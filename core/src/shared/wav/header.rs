//! The header of the WAV a recording writes, laid out as EBU Tech 3306
//! (RF64) §3.5 prescribes for a recording that may pass 4 GiB: a plain
//! RIFF/WAVE whose first chunk is a `JUNK` the size of a `ds64` chunk. While
//! the file fits the 32-bit RIFF sizes it stays an ordinary WAV; past them
//! the header turns into RF64 in place: `JUNK` becomes `ds64` with the 64-bit
//! sizes, the 32-bit sizes become `0xFFFFFFFF` and `RIFF` becomes `RF64`.

use std::io::{Seek, SeekFrom, Write};

use crate::shared::audio::{AudioSpec, SampleFormat};

use super::error::{Result, WavError};

/// `RIFF`, its size and `WAVE`.
const RIFF_HEADER_BYTES: u64 = 12;
/// A chunk's id and 32-bit size.
const CHUNK_HEADER_BYTES: u64 = 8;
/// The `ds64` payload without a table: RIFF size, data size and sample
/// count as 64-bit values, then the table length.
const DS64_BYTES: u32 = 28;
/// The `fmt ` payload of PCM and float formats, without an extension.
const FMT_BYTES: u32 = 16;

/// The header's layout: the `JUNK` that may become `ds64`, `fmt `, then the
/// data chunk's header.
const PLACEHOLDER_POS: u64 = RIFF_HEADER_BYTES;
const FMT_POS: u64 = PLACEHOLDER_POS + CHUNK_HEADER_BYTES + DS64_BYTES as u64;
/// Where the data chunk's 32-bit size sits.
pub(crate) const DATA_SIZE_POS: u64 = FMT_POS + CHUNK_HEADER_BYTES + FMT_BYTES as u64 + 4;
/// The bytes before the first sample.
pub(crate) const HEADER_BYTES: u64 = DATA_SIZE_POS + 4;

const WAVE_FORMAT_PCM: u16 = 0x0001;
const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
/// The `fmt ` format tag of each sample format a WAV here holds.
const FORMAT_TAGS: [(SampleFormat, u16); 2] = [
    (SampleFormat::Pcm16, WAVE_FORMAT_PCM),
    (SampleFormat::Float32, WAVE_FORMAT_IEEE_FLOAT),
];

fn format_tag(format: SampleFormat) -> u16 {
    FORMAT_TAGS
        .iter()
        .find(|(known, _)| *known == format)
        .map(|&(_, tag)| tag)
        .expect("every sample format has a WAV format tag")
}

/// The sample format a `fmt ` chunk describes, if a WAV here can hold it.
pub(crate) fn sample_format_of(format_tag: u16, bits_per_sample: u16) -> Option<SampleFormat> {
    FORMAT_TAGS
        .iter()
        .find(|&&(format, tag)| tag == format_tag && format.bits_per_sample() == bits_per_sample)
        .map(|&(format, _)| format)
}

pub(crate) fn validate_spec(spec: AudioSpec) -> Result<()> {
    if spec.sample_rate_hz == 0 {
        return Err(WavError::InvalidSpec("sample_rate_hz must be > 0"));
    }
    if spec.channels == 0 {
        return Err(WavError::InvalidSpec("channels must be > 0"));
    }
    Ok(())
}

/// Writes the header of a WAV with no samples yet.
pub(crate) fn write_header(file: &mut (impl Write + Seek), spec: AudioSpec) -> Result<()> {
    file.write_all(b"RIFF")?;
    file.write_all(&((HEADER_BYTES - 8) as u32).to_le_bytes())?;
    file.write_all(b"WAVE")?;

    // Room for the `ds64` chunk the header needs past 4 GiB.
    file.write_all(b"JUNK")?;
    file.write_all(&DS64_BYTES.to_le_bytes())?;
    file.write_all(&[0; DS64_BYTES as usize])?;

    debug_assert_eq!(file.stream_position()?, FMT_POS);
    file.write_all(b"fmt ")?;
    file.write_all(&FMT_BYTES.to_le_bytes())?;
    file.write_all(&format_tag(spec.sample_format).to_le_bytes())?;
    file.write_all(&spec.channels.to_le_bytes())?;
    file.write_all(&spec.sample_rate_hz.to_le_bytes())?;
    let block_align = spec.bytes_per_frame();
    let byte_rate = spec
        .sample_rate_hz
        .checked_mul(u32::from(block_align))
        .ok_or(WavError::InvalidSpec("byte_rate overflow"))?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&block_align.to_le_bytes())?;
    file.write_all(&spec.bits_per_sample().to_le_bytes())?;

    file.write_all(b"data")?;
    file.write_all(&0u32.to_le_bytes())?;
    debug_assert_eq!(file.stream_position()?, HEADER_BYTES);
    Ok(())
}

/// Writes the sizes of `data_bytes` of samples, `frames` frames, into the
/// header, as RIFF while they fit in 32 bits and as RF64 past that. The
/// samples are 2 or 4 bytes, so `data_bytes` is even and needs no pad byte.
/// Leaves the file positioned at its end.
pub(crate) fn patch_sizes(
    file: &mut (impl Write + Seek),
    data_bytes: u64,
    frames: u64,
) -> Result<()> {
    let riff_size = (HEADER_BYTES - 8)
        .checked_add(data_bytes)
        .ok_or(WavError::FileTooLarge)?;
    match (u32::try_from(riff_size), u32::try_from(data_bytes)) {
        (Ok(riff_size), Ok(data_bytes)) => write_riff_sizes(file, riff_size, data_bytes)?,
        _ => write_rf64_sizes(file, riff_size, data_bytes, frames)?,
    }
    file.seek(SeekFrom::End(0))?;
    Ok(())
}

fn write_riff_sizes(file: &mut (impl Write + Seek), riff_size: u32, data_bytes: u32) -> Result<()> {
    file.seek(SeekFrom::Start(4))?;
    file.write_all(&riff_size.to_le_bytes())?;
    file.seek(SeekFrom::Start(DATA_SIZE_POS))?;
    file.write_all(&data_bytes.to_le_bytes())?;
    Ok(())
}

/// The RF64 form of the sizes (EBU Tech 3306 §3.5): the 32-bit fields say
/// `0xFFFFFFFF`, "don't use this data", and `ds64` holds the real ones.
pub(crate) fn write_rf64_sizes(
    file: &mut (impl Write + Seek),
    riff_size: u64,
    data_bytes: u64,
    frames: u64,
) -> Result<()> {
    file.seek(SeekFrom::Start(0))?;
    file.write_all(b"RF64")?;
    file.write_all(&u32::MAX.to_le_bytes())?;
    file.seek(SeekFrom::Start(PLACEHOLDER_POS))?;
    file.write_all(b"ds64")?;
    file.write_all(&DS64_BYTES.to_le_bytes())?;
    file.write_all(&riff_size.to_le_bytes())?;
    file.write_all(&data_bytes.to_le_bytes())?;
    file.write_all(&frames.to_le_bytes())?;
    file.write_all(&0u32.to_le_bytes())?; // no table of other chunk sizes
    file.seek(SeekFrom::Start(DATA_SIZE_POS))?;
    file.write_all(&u32::MAX.to_le_bytes())?;
    Ok(())
}
