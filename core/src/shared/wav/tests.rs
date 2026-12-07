use std::fs::File;
use std::io::{Cursor, Read};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::shared::audio::{AudioSpec, SampleFormat};

use super::header::{DATA_SIZE_POS, HEADER_BYTES, patch_sizes, write_header, write_rf64_sizes};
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
    // EBU Tech 3306 §3.5: a JUNK chunk first, the size of a ds64 chunk.
    assert_eq!(&data[12..16], b"JUNK");
    assert_eq!(read_u32_le(&data, 16), 28);
    assert_eq!(&data[48..52], b"fmt ");
    assert_eq!(&data[72..76], b"data");

    assert_eq!(read_u32_le(&data, 76), 8);
    assert_eq!(read_u32_le(&data, 4), 80 + 8 - 8);
    assert_eq!(data.len(), 80 + 8);
}

#[test]
fn sizes_past_4_gib_turn_the_header_into_rf64() {
    let spec = AudioSpec::new(48_000, 2, SampleFormat::Pcm16);
    let mut cursor = Cursor::new(Vec::new());
    write_header(&mut cursor, spec).unwrap();

    // The largest data a RIFF size can describe, then 4 bytes more.
    let riff_limit = u64::from(u32::MAX) - (HEADER_BYTES - 8);
    patch_sizes(&mut cursor, riff_limit, riff_limit / 4).unwrap();
    let header = cursor.get_ref().clone();
    assert_eq!(&header[0..4], b"RIFF");
    assert_eq!(read_u32_le(&header, 4), u32::MAX);
    assert_eq!(&header[12..16], b"JUNK");

    let data_bytes = riff_limit + 4;
    patch_sizes(&mut cursor, data_bytes, data_bytes / 4).unwrap();
    let header = cursor.into_inner();
    assert_eq!(&header[0..4], b"RF64");
    assert_eq!(read_u32_le(&header, 4), u32::MAX);
    assert_eq!(read_u32_le(&header, 76), u32::MAX);
    assert_eq!(&header[12..16], b"ds64");
    assert_eq!(read_u32_le(&header, 16), 28);
    let u64_at = |offset: usize| u64::from_le_bytes(header[offset..offset + 8].try_into().unwrap());
    assert_eq!(u64_at(20), data_bytes + HEADER_BYTES - 8);
    assert_eq!(u64_at(28), data_bytes);
    assert_eq!(u64_at(36), data_bytes / 4);
    assert_eq!(read_u32_le(&header, 44), 0);
    // The rest of the header is untouched.
    assert_eq!(&header[48..52], b"fmt ");
    assert_eq!(&header[72..76], b"data");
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
    write_header(&mut cursor, AudioSpec::new(16_000, 1, SampleFormat::Pcm16)).unwrap();
    let mut bytes = cursor.into_inner();
    let size_pos = DATA_SIZE_POS as usize;
    bytes[size_pos..size_pos + 4].copy_from_slice(&declared.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes.extend_from_slice(trailing);
    bytes
}

/// The same audio with the sizes in a `ds64` chunk, as `form` (`RF64` or
/// `BW64`), declaring `declared` bytes of data.
fn rf64_bytes(form: &[u8; 4], declared: u64, samples: &[i16]) -> Vec<u8> {
    let mut cursor = Cursor::new(wav_bytes(0, samples, &[]));
    write_rf64_sizes(
        &mut cursor,
        declared + HEADER_BYTES - 8,
        declared,
        declared / 2,
    )
    .unwrap();
    let mut bytes = cursor.into_inner();
    bytes[0..4].copy_from_slice(form);
    bytes
}

fn frames_read(bytes: &[u8]) -> Result<Vec<f32>, WavError> {
    let dir = TempDir::new("qaptar-wav-reader-test");
    let path = dir.path.join("in.wav");
    std::fs::write(&path, bytes).unwrap();
    WavReader::open(&path)?.read_frames_f32_interleaved(0, usize::MAX)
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
fn audio_too_short_for_a_chunk_after_the_declared_size_is_read() {
    assert_eq!(frames_read(&wav_bytes(8, &SAMPLES, &[])).unwrap().len(), 6);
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
fn rf64_and_bw64_read_the_data_size_from_ds64() {
    for form in [b"RF64", b"BW64"] {
        let read = frames_read(&rf64_bytes(form, 8, &SAMPLES)).unwrap();
        assert_eq!(
            read.len(),
            6,
            "an RF64 header patched before the last writes"
        );
        let mut list = b"LIST".to_vec();
        list.extend_from_slice(&4u32.to_le_bytes());
        list.extend_from_slice(b"INFO");
        let mut bytes = rf64_bytes(form, 12, &SAMPLES);
        bytes.extend_from_slice(&list);
        assert_eq!(frames_read(&bytes).unwrap().len(), 6);
    }
}

#[test]
fn rf64_without_ds64_is_refused() {
    let mut bytes = wav_bytes(u32::MAX, &SAMPLES, &[]);
    bytes[0..4].copy_from_slice(b"RF64");
    assert!(matches!(
        frames_read(&bytes),
        Err(WavError::InvalidWav("RF64 without a ds64 chunk"))
    ));
}

#[test]
fn a_header_cut_before_the_data_size_has_no_audio() {
    let mut bytes = wav_bytes(0, &[], &[]);
    bytes.truncate(DATA_SIZE_POS as usize);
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
    let samples = r.read_frames_f32_interleaved(0, usize::MAX).unwrap();
    assert_eq!(samples.len(), 4);
    assert!((samples[0] - 0.0).abs() < 1e-6);
    assert!((samples[1] - 0.5).abs() < 1e-3);
    assert!((samples[2] + 0.5).abs() < 1e-3);
    assert!(samples[3] <= 1.0);
}

#[test]
fn each_written_format_reads_back_and_another_is_refused() {
    let dir = TempDir::new("qaptar-wav-format-test");
    let path = dir.path.join("float.wav");
    let spec = AudioSpec::new(48_000, 2, SampleFormat::Float32);
    let mut w = WavWriter::create(&path, spec).unwrap();
    w.write_f32_interleaved(&[0.25, -0.5]).unwrap();
    w.finalize().unwrap();
    let mut r = WavReader::open(&path).unwrap();
    assert_eq!(r.spec(), spec);
    assert_eq!(
        r.read_frames_f32_interleaved(0, usize::MAX).unwrap(),
        [0.25, -0.5]
    );

    // PCM at 24 bits: the format tag of PCM16 with another sample size.
    let mut bytes = wav_bytes(0, &SAMPLES, &[]);
    let bits_pos = DATA_SIZE_POS as usize - 6; // before `data` and its size
    bytes[bits_pos..bits_pos + 2].copy_from_slice(&24u16.to_le_bytes());
    assert!(matches!(frames_read(&bytes), Err(WavError::InvalidWav(_))));
}
