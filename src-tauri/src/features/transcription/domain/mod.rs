use serde::{Deserialize, Serialize};

mod run_state;

pub use run_state::{
    ChunkRunState, ChunkStatus, TranscriptionChunkResult, TranscriptionRunChunking,
    TranscriptionRunState, TranscriptionRunWavRef,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRef {
    pub repo_id: String,
    pub revision: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
