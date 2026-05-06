mod engine;
mod model_resolver;

pub use engine::{
    TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionEngineResponse,
};
pub use model_resolver::{
    ModelDownloadProgress, ModelDownloadProgressFn, ModelResolverPort, ResolveModelOptions,
    ResolvedModel, ResolvedModelKind, ResolvedParakeetTdtModel, ResolvedWhisperModel,
};

use std::sync::Arc;

#[derive(Clone)]
pub struct TranscriptionPorts {
    pub engine: Arc<dyn TranscriptionEnginePort>,
    pub model_resolver: Arc<dyn ModelResolverPort>,
}
