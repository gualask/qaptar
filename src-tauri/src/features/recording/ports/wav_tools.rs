use std::path::Path;

use crate::shared::error::AppResult;

pub trait WavToolsPort: Send + Sync {
    fn repair_in_place(&self, path: &Path) -> AppResult<()>;
}
