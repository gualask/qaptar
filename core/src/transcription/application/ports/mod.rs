mod engine;
mod model_files;
mod model_store;
mod preferences;
mod run_store;
mod wav_source;

pub use engine::{
    ENGINE_SAMPLE_RATE_HZ, EngineTranscript, TranscriptionEnginePort, TranscriptionEngineRequest,
    engine_audio_seconds,
};
pub use model_files::ModelFilesPort;
pub use model_store::{ModelStorePort, ResolvedModel};
pub use preferences::{ModelLocations, ModelLocationsPort, TranscriptionPreferencesPort};
pub use run_store::RunStorePort;
pub use wav_source::{WavFrames, WavSourcePort};

use std::sync::Arc;

#[derive(Clone)]
pub struct TranscriptionPorts {
    pub engine: Arc<dyn TranscriptionEnginePort>,
    pub model_store: Arc<dyn ModelStorePort>,
    pub model_files: Arc<dyn ModelFilesPort>,
    pub wav_source: Arc<dyn WavSourcePort>,
    pub run_store: Arc<dyn RunStorePort>,
}
