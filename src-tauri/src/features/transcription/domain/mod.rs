use serde::{Deserialize, Serialize};

mod run_state;
mod supported_models;

pub use run_state::{
    ChunkRunState, ChunkStatus, TranscriptionChunkResult, TranscriptionRunChunking,
    TranscriptionRunState, TranscriptionRunWavRef,
};
pub use supported_models::{
    is_supported_transcription_model, is_supported_transcription_repo_id,
    is_supported_whisper_model, is_supported_whisper_repo_id, lookup_supported_transcription_model,
    lookup_supported_transcription_model_by_repo_id, supported_transcription_models,
    supported_whisper_models, SupportedTranscriptionModelDef, SupportedWhisperModelDef,
    TranscriptionModelKind,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ModelRef {
    pub repo_id: String,
    pub revision: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ModelRefPatch {
    pub repo_id: Option<String>,
    pub revision: Option<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TranscriptionOptions {
    pub model: ModelRef,
    pub language: Option<String>,
    pub return_timestamps: bool,
    #[serde(default = "default_max_new_tokens")]
    pub max_new_tokens: usize,
}

fn default_max_new_tokens() -> usize {
    256
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TranscriptionOptionsPatch {
    pub model: Option<ModelRefPatch>,
    pub language: Option<Option<String>>,
    pub return_timestamps: Option<bool>,
    pub max_new_tokens: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    pub t0_s: f32,
    pub t1_s: f32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transcript {
    pub text: String,
    pub segments: Option<Vec<Segment>>,
}
