use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::AppError;
use crate::shared::kernel::error::AppResult;
use crate::shared::wav::WavReader;
use crate::transcription::application::ports::{DecodedWav, WavSourcePort};
use crate::transcription::domain::TranscriptionRunWavRef;

pub struct FormatsWavSourcePort;

impl WavSourcePort for FormatsWavSourcePort {
    fn is_file(&self, path: &std::path::Path) -> bool {
        path.is_file()
    }

    fn read_f32_interleaved(&self, path: &std::path::Path) -> AppResult<DecodedWav> {
        let mut reader = anyhow_map::run("wav open", || Ok(WavReader::open(path)?))?;
        let interleaved_f32 =
            anyhow_map::run("wav read", || Ok(reader.read_all_f32_interleaved()?))?;
        Ok(DecodedWav {
            spec: reader.spec(),
            interleaved_f32,
        })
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
