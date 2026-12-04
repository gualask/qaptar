use std::path::Path;
use std::sync::Arc;

use crate::recording::application::ports::WavToolsPort;
use crate::shared::kernel::error::AppResult;

pub struct WavToolsPorts {
    pub wav_tools: Arc<dyn WavToolsPort>,
}

pub struct WavToolsService {
    ports: WavToolsPorts,
}

impl WavToolsService {
    pub fn new(ports: WavToolsPorts) -> Self {
        Self { ports }
    }

    pub fn repair_in_place(&self, path: &Path) -> AppResult<()> {
        self.ports.wav_tools.repair_in_place(path)
    }
}
