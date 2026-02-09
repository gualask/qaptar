use anyhow::Context;

use crate::features::recording::ports::wav_tools::WavToolsPort;
use crate::infrastructure::error;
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
