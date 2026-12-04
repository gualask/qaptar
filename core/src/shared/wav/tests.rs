use std::fs::File;
use std::io::{BufWriter, Read, Write};

use crate::shared::audio::{AudioSpec, SampleFormat};

use super::header::write_header_placeholder;
use super::{repair_in_place, WavError, WavReader, WavWriter};

struct TempDir {
    path: std::path::PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("{prefix}-{nanos}"));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

#[test]
fn writes_valid_pcm16_header_and_sizes() {
    let dir = TempDir::new("qaptar-wav-test");
    let path = dir.path.join("out.wav");

    let spec = AudioSpec::new(48_000, 2, SampleFormat::Pcm16);
    let mut w = WavWriter::create(&path, spec).unwrap();
    w.write_pcm16_interleaved(&[0i16, 1i16, -2i16, 3i16])
        .unwrap();
    w.finalize().unwrap();

    let mut data = Vec::new();
    File::open(&path).unwrap().read_to_end(&mut data).unwrap();

    assert_eq!(&data[0..4], b"RIFF");
    assert_eq!(&data[8..12], b"WAVE");
    assert_eq!(&data[12..16], b"fmt ");
    assert_eq!(&data[36..40], b"data");

    let data_size = read_u32_le(&data, 40);
    assert_eq!(data_size, 8);

    let riff_size = read_u32_le(&data, 4);
    assert_eq!(riff_size, 44 + 8 - 8);
}

#[test]
fn errors_on_wrong_sample_format() {
    let dir = TempDir::new("qaptar-wav-test");
    let path = dir.path.join("out.wav");

    let spec = AudioSpec::new(16_000, 1, SampleFormat::Pcm16);
    let mut w = WavWriter::create(&path, spec).unwrap();
    let err = w.write_f32_interleaved(&[0.0f32]).unwrap_err();
    assert!(matches!(err, WavError::WrongSampleFormat { .. }));
}

#[test]
fn repair_in_place_patches_sizes_from_file_length() {
    let dir = TempDir::new("qaptar-wav-repair-test");
    let path = dir.path.join("out.wav");

    let spec = AudioSpec::new(48_000, 2, SampleFormat::Pcm16);
    let file = File::create(&path).unwrap();
    let mut writer = BufWriter::new(file);
    let _ = write_header_placeholder(&mut writer, spec).unwrap();
    writer.write_all(&[0u8; 16]).unwrap();
    writer.flush().unwrap();
    drop(writer);

    repair_in_place(&path).unwrap();

    let mut data = Vec::new();
    File::open(&path).unwrap().read_to_end(&mut data).unwrap();
    assert_eq!(&data[0..4], b"RIFF");
    assert_eq!(&data[8..12], b"WAVE");
    assert_eq!(&data[36..40], b"data");

    let data_size = read_u32_le(&data, 40);
    assert_eq!(data_size, 16);

    let riff_size = read_u32_le(&data, 4);
    assert_eq!(riff_size, 44 + 16 - 8);
}

#[test]
fn reader_opens_and_reads_pcm16_samples_as_f32() {
    let dir = TempDir::new("qaptar-wav-reader-test");
    let path = dir.path.join("out.wav");

    let spec = AudioSpec::new(16_000, 1, SampleFormat::Pcm16);
    let mut w = WavWriter::create(&path, spec).unwrap();
    w.write_pcm16_interleaved(&[0i16, 16384i16, -16384i16, 32767i16])
        .unwrap();
    w.finalize().unwrap();

    let mut r = WavReader::open(&path).unwrap();
    assert_eq!(r.spec(), spec);
    let samples = r.read_all_f32_interleaved().unwrap();
    assert_eq!(samples.len(), 4);
    assert!((samples[0] - 0.0).abs() < 1e-6);
    assert!((samples[1] - 0.5).abs() < 1e-3);
    assert!((samples[2] + 0.5).abs() < 1e-3);
    assert!(samples[3] <= 1.0);
}
