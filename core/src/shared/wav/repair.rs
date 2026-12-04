use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use super::error::{Result, WavError};

/// Best-effort in-place repair for qaptar WAV files whose header sizes weren't patched
/// (e.g. if the process crashed before `finalize()`).
pub fn repair_in_place(path: impl AsRef<Path>) -> Result<()> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path.as_ref())?;

    let file_len = file.metadata()?.len();
    if file_len < 12 {
        return Err(WavError::InvalidWav("file too small"));
    }
    if file_len > (u32::MAX as u64) + 8 {
        return Err(WavError::FileTooLarge);
    }

    file.seek(SeekFrom::Start(0))?;
    let riff = read_chunk_id(&mut file)?;
    if &riff != b"RIFF" {
        return Err(WavError::InvalidWav("missing RIFF header"));
    }
    let _old_riff_size = read_u32_le(&mut file)?;
    let wave = read_chunk_id(&mut file)?;
    if &wave != b"WAVE" {
        return Err(WavError::InvalidWav("missing WAVE header"));
    }

    let mut pos: u64 = 12;
    while pos + 8 <= file_len {
        file.seek(SeekFrom::Start(pos))?;
        let id = read_chunk_id(&mut file)?;
        let chunk_size = read_u32_le(&mut file)? as u64;
        let payload_pos = pos + 8;

        if &id == b"data" {
            if payload_pos > file_len {
                return Err(WavError::InvalidWav("invalid data chunk offset"));
            }

            let data_size = file_len - payload_pos;
            if data_size > u32::MAX as u64 {
                return Err(WavError::FileTooLarge);
            }

            let riff_size = file_len - 8;
            if riff_size > u32::MAX as u64 {
                return Err(WavError::FileTooLarge);
            }

            write_u32_le_at(&mut file, 4, riff_size as u32)?;
            write_u32_le_at(&mut file, pos + 4, data_size as u32)?;
            file.flush()?;
            return Ok(());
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

    Err(WavError::DataChunkNotFound)
}

fn read_chunk_id(file: &mut File) -> Result<[u8; 4]> {
    let mut id = [0u8; 4];
    file.read_exact(&mut id)?;
    Ok(id)
}

fn read_u32_le(file: &mut File) -> Result<u32> {
    let mut buf = [0u8; 4];
    file.read_exact(&mut buf)?;
    Ok(u32::from_le_bytes(buf))
}

fn write_u32_le_at(file: &mut File, offset: u64, value: u32) -> Result<()> {
    file.seek(SeekFrom::Start(offset))?;
    file.write_all(&value.to_le_bytes())?;
    Ok(())
}
