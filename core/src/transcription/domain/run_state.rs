use serde::{Deserialize, Serialize};

use super::{Transcript, TranscriptionOptions};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionRunWavRef {
    pub path: String,
    pub size_bytes: u64,
    pub modified_unix_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionRunState {
    pub schema_version: u32,
    pub created_unix_ms: u64,
    pub wav: TranscriptionRunWavRef,
    /// The rate of the audio the chunks' samples count.
    pub sample_rate_hz: u32,
    pub base_options: TranscriptionOptions,
    pub chunks: Vec<ChunkRunState>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChunkStatus {
    Pending,
    Done,
    Error,
}

impl ChunkStatus {
    /// Whether the chunk still needs a transcript: one that failed is
    /// transcribed again when the run resumes, like one never reached.
    pub fn awaits_transcription(self) -> bool {
        self != ChunkStatus::Done
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionChunkResult {
    pub text: String,
}

impl From<Transcript> for TranscriptionChunkResult {
    fn from(value: Transcript) -> Self {
        Self { text: value.text }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkRunState {
    pub index: u32,
    pub start_sample: u64,
    pub len_samples: u32,
    pub status: ChunkStatus,
    pub options_used: TranscriptionOptions,
    #[serde(default)]
    pub result: Option<TranscriptionChunkResult>,
    #[serde(default)]
    pub error: Option<String>,
}

/// The number the user reads for the chunk at `index`: chunks count from 1.
pub fn chunk_number(index: u32) -> u32 {
    index.saturating_add(1)
}

#[cfg(test)]
mod tests {
    use super::{ChunkStatus, chunk_number};

    #[test]
    fn chunks_count_from_one() {
        assert_eq!(chunk_number(0), 1);
        assert_eq!(chunk_number(u32::MAX), u32::MAX);
    }

    #[test]
    fn a_failed_chunk_is_transcribed_again_like_one_never_reached() {
        assert!(ChunkStatus::Pending.awaits_transcription());
        assert!(ChunkStatus::Error.awaits_transcription());
        assert!(!ChunkStatus::Done.awaits_transcription());
    }
}
