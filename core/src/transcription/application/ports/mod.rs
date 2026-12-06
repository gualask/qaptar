mod engine;
mod hardware;
mod model_files;
mod model_store;
mod preferences;
mod run_store;
mod wav_source;

pub use engine::{
    TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionEngineResponse,
};
pub use hardware::HardwareProbePort;
pub use model_files::ModelFilesPort;
pub use model_store::{ModelStorePort, ResolvedModel, ResolvedParakeetTdtModel};
pub use preferences::{ModelLocations, ModelLocationsPort, TranscriptionPreferencesPort};
pub use run_store::RunStorePort;
pub use wav_source::{DecodedWav, WavSourcePort};

use std::sync::Arc;

#[derive(Clone)]
pub struct TranscriptionPorts {
    pub engine: Arc<dyn TranscriptionEnginePort>,
    pub model_store: Arc<dyn ModelStorePort>,
    pub model_files: Arc<dyn ModelFilesPort>,
    pub hardware: Arc<dyn HardwareProbePort>,
    pub wav_source: Arc<dyn WavSourcePort>,
    pub run_store: Arc<dyn RunStorePort>,
}
