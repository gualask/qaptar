use serde::{Deserialize, Serialize};

use super::{Segment, Transcript};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionRunWavRef {
    pub path: String,
    pub size_bytes: u64,
    pub modified_unix_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionRunChunking {
    pub sample_rate_hz: u32,
    pub chunk_len_s: f32,
    pub overlap_s: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionRunState {
    pub schema_version: u32,
    pub created_unix_ms: u64,
    pub wav: TranscriptionRunWavRef,
    pub chunking: TranscriptionRunChunking,
    pub base_options: serde_json::Value,
    pub chunks: Vec<ChunkRunState>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChunkStatus {
    Pending,
    Done,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionChunkResult {
    pub text: String,
    pub segments: Option<Vec<Segment>>,
}

impl From<Transcript> for TranscriptionChunkResult {
    fn from(value: Transcript) -> Self {
        Self {
            text: value.text,
            segments: value.segments,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkRunState {
    pub index: u32,
    pub start_sample: u64,
    pub len_samples: u32,
    pub status: ChunkStatus,
    #[serde(default)]
    pub options_override: serde_json::Value,
    #[serde(default)]
    pub options_used: serde_json::Value,
    #[serde(default)]
    pub result: Option<TranscriptionChunkResult>,
    #[serde(default)]
    pub error: Option<String>,
}

