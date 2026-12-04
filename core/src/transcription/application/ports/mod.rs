mod engine;
mod hardware;
mod model_resolver;
mod preferences;
mod run_store;
mod wav_source;

pub use engine::{
    TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionEngineResponse,
};
pub use hardware::HardwareProbePort;
pub use model_resolver::{
    ModelDownloadProgress, ModelDownloadProgressFn, ModelResolverPort, ResolveModelOptions,
    ResolvedModel, ResolvedModelKind, ResolvedParakeetTdtModel,
};
pub use preferences::TranscriptionPreferencesPort;
pub use run_store::RunStorePort;
pub use wav_source::{DecodedWav, WavSourcePort};

use std::sync::Arc;

#[derive(Clone)]
pub struct TranscriptionPorts {
    pub engine: Arc<dyn TranscriptionEnginePort>,
    pub model_resolver: Arc<dyn ModelResolverPort>,
    pub hardware: Arc<dyn HardwareProbePort>,
    pub wav_source: Arc<dyn WavSourcePort>,
    pub run_store: Arc<dyn RunStorePort>,
}
