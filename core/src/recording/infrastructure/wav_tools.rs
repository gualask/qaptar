use anyhow::Context;

use crate::recording::application::ports::WavToolsPort;
use crate::shared::kernel::anyhow_map;
use crate::shared::kernel::error::AppResult;

pub struct FormatsWavToolsPort;

impl WavToolsPort for FormatsWavToolsPort {
    fn repair_in_place(&self, path: &std::path::Path) -> AppResult<()> {
        anyhow_map::run("wav repair", || {
            crate::shared::wav::repair_in_place(path).context("repair_in_place failed")?;
            Ok(())
        })
    }
}
