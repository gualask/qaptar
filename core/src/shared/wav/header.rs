use std::io::{Seek, SeekFrom, Write};

use crate::shared::audio::AudioSpec;

use super::error::{Result, WavError};

pub(crate) fn validate_spec(spec: AudioSpec) -> Result<()> {
    if spec.sample_rate_hz == 0 {
        return Err(WavError::InvalidSpec("sample_rate_hz must be > 0"));
    }
    if spec.channels == 0 {
        return Err(WavError::InvalidSpec("channels must be > 0"));
    }
    Ok(())
}

pub(crate) fn write_header_placeholder(
    file: &mut (impl Write + Seek),
    spec: AudioSpec,
) -> Result<u64> {
    // RIFF header
    file.write_all(b"RIFF")?;
    file.write_all(&0u32.to_le_bytes())?; // chunk size (patched later)
    file.write_all(b"WAVE")?;

    // fmt chunk
    file.write_all(b"fmt ")?;
    file.write_all(&16u32.to_le_bytes())?; // PCM header size
    file.write_all(&spec.wav_audio_format_tag().to_le_bytes())?;
    file.write_all(&spec.channels.to_le_bytes())?;
    file.write_all(&spec.sample_rate_hz.to_le_bytes())?;

    let block_align = spec.bytes_per_frame();
    let byte_rate = spec
        .sample_rate_hz
        .checked_mul(block_align as u32)
        .ok_or(WavError::InvalidSpec("byte_rate overflow"))?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&block_align.to_le_bytes())?;
    file.write_all(&spec.bits_per_sample().to_le_bytes())?;

    // data chunk
    file.write_all(b"data")?;
    let data_size_pos = file.stream_position()?;
    file.write_all(&0u32.to_le_bytes())?; // data size (patched later)

    Ok(data_size_pos)
}

pub(crate) fn patch_sizes(
    file: &mut (impl Write + Seek),
    data_size_pos: u64,
    data_bytes: u32,
) -> Result<()> {
    // Patch data chunk size.
    file.seek(SeekFrom::Start(data_size_pos))?;
    file.write_all(&data_bytes.to_le_bytes())?;

    // Patch RIFF chunk size = file_size - 8.
    // WAV header we write is 44 bytes, so total size is 44 + data_bytes.
    let file_size = 44u32
        .checked_add(data_bytes)
        .ok_or(WavError::InvalidSpec("file size overflow"))?;
    let riff_chunk_size = file_size
        .checked_sub(8)
        .ok_or(WavError::InvalidSpec("file size too small"))?;

    file.seek(SeekFrom::Start(4))?;
    file.write_all(&riff_chunk_size.to_le_bytes())?;

    // Seek back to end for good measure.
    file.seek(SeekFrom::End(0))?;
    Ok(())
}
