use anyhow::Context;

use crate::features::recording::ports::wav_tools::WavToolsPort;
use crate::features::transcription::ports::{DecodedWav, WavSourcePort};
use crate::infrastructure::error;
use crate::infrastructure::formats::wav::WavReader;
use crate::shared::error::AppResult;

pub struct FormatsWavToolsPort;

impl WavToolsPort for FormatsWavToolsPort {
    fn repair_in_place(&self, path: &std::path::Path) -> AppResult<()> {
        error::run("wav repair", || {
            crate::infrastructure::formats::wav::repair_in_place(path)
                .context("repair_in_place failed")?;
            Ok(())
        })
    }
}

pub struct FormatsWavSourcePort;

impl WavSourcePort for FormatsWavSourcePort {
    fn read_f32_interleaved(&self, path: &std::path::Path) -> AppResult<DecodedWav> {
        let mut reader = error::run("wav open", || Ok(WavReader::open(path)?))?;
        let interleaved_f32 = error::run("wav read", || Ok(reader.read_all_f32_interleaved()?))?;
        Ok(DecodedWav {
            spec: reader.spec(),
            interleaved_f32,
        })
    }
}
