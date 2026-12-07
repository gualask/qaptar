use crate::shared::audio::AudioSpec;
use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::AppError;
use crate::shared::kernel::error::AppResult;
use crate::shared::wav::WavReader;
use crate::transcription::application::ports::{WavFrames, WavSourcePort};
use crate::transcription::domain::TranscriptionRunWavRef;

pub struct FormatsWavSourcePort;

impl WavSourcePort for FormatsWavSourcePort {
    fn is_file(&self, path: &std::path::Path) -> bool {
        path.is_file()
    }

    fn open_frames(&self, path: &std::path::Path) -> AppResult<Box<dyn WavFrames>> {
        let reader = anyhow_map::run("wav open", || Ok(WavReader::open(path)?))?;
        Ok(Box::new(WavFileFrames {
            reader,
            next_frame: 0,
        }))
    }

    fn fingerprint(&self, path: &std::path::Path) -> AppResult<TranscriptionRunWavRef> {
        let meta = std::fs::metadata(path).map_err(|e| AppError::io_path("stat wav", path, e))?;
        let modified_unix_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        Ok(TranscriptionRunWavRef {
            path: path.display().to_string(),
            size_bytes: meta.len(),
            modified_unix_ms,
        })
    }
}

/// A WAV file read in order from its first frame.
struct WavFileFrames {
    reader: WavReader,
    next_frame: u64,
}

impl WavFrames for WavFileFrames {
    fn spec(&self) -> AudioSpec {
        self.reader.spec()
    }

    fn total_frames(&self) -> u64 {
        self.reader.total_frames()
    }

    fn read_next(&mut self, frames: usize) -> AppResult<Vec<f32>> {
        let samples = anyhow_map::run("wav read", || {
            Ok(self
                .reader
                .read_frames_f32_interleaved(self.next_frame, frames)?)
        })?;
        let channels = usize::from(self.reader.spec().channels.max(1));
        self.next_frame += (samples.len() / channels) as u64;
        Ok(samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::audio::SampleFormat;
    use crate::shared::wav::WavWriter;

    #[test]
    fn a_wav_read_in_blocks_gives_every_frame_once_in_order() {
        let path =
            std::env::temp_dir().join(format!("qaptar-wav-frames-{}.wav", std::process::id()));
        let spec = AudioSpec::new(16_000, 2, SampleFormat::Float32);
        let samples: Vec<f32> = (0..14).map(|n| n as f32 / 16.).collect();
        let mut writer = WavWriter::create(&path, spec).unwrap();
        writer.write_f32_interleaved(&samples).unwrap();
        writer.finalize().unwrap();

        let mut frames = FormatsWavSourcePort.open_frames(&path).unwrap();
        let mut read = Vec::new();
        loop {
            let block = frames.read_next(3).unwrap();
            if block.is_empty() {
                break;
            }
            assert!(block.len() <= 6);
            read.extend(block);
        }
        std::fs::remove_file(&path).unwrap();
        assert_eq!(read, samples);
    }
}
