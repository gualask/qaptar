use std::fs::File;
use std::io::{Cursor, Read};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::shared::audio::{AudioSpec, SampleFormat};

use super::header::write_header_placeholder;
use super::{WavError, WavReader, WavWriter};

struct TempDir {
    path: std::path::PathBuf,
}

impl TempDir {
    /// A directory of its own for each call: tests run in parallel, and the
    /// clock alone can give two of them the same name.
    fn new(prefix: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "{prefix}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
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
fn samples_are_written_as_little_endian_bytes() {
    let dir = TempDir::new("qaptar-wav-bytes-test");
    let bytes_of = |name: &str, format, write: &dyn Fn(&mut WavWriter)| {
        let path = dir.path.join(name);
        let mut w = WavWriter::create(&path, AudioSpec::new(16_000, 1, format)).unwrap();
        write(&mut w);
        w.finalize().unwrap();
        std::fs::read(&path).unwrap()
    };

    let pcm = bytes_of("pcm.wav", SampleFormat::Pcm16, &|w| {
        w.write_pcm16_interleaved(&[1, -2, 0x1234]).unwrap()
    });
    assert!(pcm.ends_with(&[0x01, 0x00, 0xFE, 0xFF, 0x34, 0x12]));

    let float = bytes_of("float.wav", SampleFormat::Float32, &|w| {
        w.write_f32_interleaved(&[1.0, -0.5]).unwrap()
    });
    assert!(float.ends_with(&[0x00, 0x00, 0x80, 0x3F, 0x00, 0x00, 0x00, 0xBF]));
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

/// A 16 kHz mono PCM16 WAV with `samples` after the header, whose data size
/// field says `declared`, followed by `trailing` bytes.
fn wav_bytes(declared: u32, samples: &[i16], trailing: &[u8]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    let size_pos =
        write_header_placeholder(&mut cursor, AudioSpec::new(16_000, 1, SampleFormat::Pcm16))
            .unwrap() as usize;
    let mut bytes = cursor.into_inner();
    bytes[size_pos..size_pos + 4].copy_from_slice(&declared.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes.extend_from_slice(trailing);
    bytes
}

fn frames_read(bytes: &[u8]) -> Result<Vec<f32>, WavError> {
    let dir = TempDir::new("qaptar-wav-reader-test");
    let path = dir.path.join("in.wav");
    std::fs::write(&path, bytes).unwrap();
    WavReader::open(&path)?.read_all_f32_interleaved()
}

const SAMPLES: [i16; 6] = [100, 200, 300, 400, 500, 600];

#[test]
fn a_header_never_patched_reads_the_audio_to_the_end_of_the_file() {
    assert_eq!(frames_read(&wav_bytes(0, &SAMPLES, &[])).unwrap().len(), 6);
}

#[test]
fn a_header_patched_before_the_last_writes_reads_the_audio_to_the_end_of_the_file() {
    let read = frames_read(&wav_bytes(4, &SAMPLES, &[])).unwrap();
    assert_eq!(read.len(), 6);
    assert!((read[5] - 600. / 32768.).abs() < 1e-6);
}

#[test]
fn a_truncated_file_reads_the_audio_it_holds() {
    assert_eq!(
        frames_read(&wav_bytes(1000, &SAMPLES, &[])).unwrap().len(),
        6
    );
}

#[test]
fn an_interrupted_write_drops_the_half_frame_at_the_end() {
    assert_eq!(frames_read(&wav_bytes(0, &SAMPLES, &[7])).unwrap().len(), 6);
}

#[test]
fn a_chunk_after_the_data_is_not_read_as_audio() {
    let mut list = b"LIST".to_vec();
    list.extend_from_slice(&4u32.to_le_bytes());
    list.extend_from_slice(b"INFO");
    let read = frames_read(&wav_bytes(12, &SAMPLES, &list)).unwrap();
    assert_eq!(read.len(), 6);
}

#[test]
fn a_header_cut_before_the_data_size_has_no_audio() {
    let mut bytes = wav_bytes(0, &[], &[]);
    bytes.truncate(40);
    assert!(matches!(
        frames_read(&bytes),
        Err(WavError::DataChunkNotFound)
    ));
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
