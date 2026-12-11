use serde::{Deserialize, Serialize};

use super::{SpeakerTurn, TimedWord, Transcript, TranscriptionOptions};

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
    /// What the search for who speaks when gave: only for a run with
    /// `speaker_lines`, once its chunks are done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speakers: Option<Speakers>,
}

impl TranscriptionRunState {
    /// What the run has to do next, `None` once it is done: first the
    /// chunks that await a transcript, then, for a run with
    /// `speaker_lines`, the speakers, until they were looked for.
    pub fn next_step(&self) -> Option<RunStep> {
        if self.chunks.is_empty()
            || self
                .chunks
                .iter()
                .any(|chunk| chunk.status.awaits_transcription())
        {
            Some(RunStep::Chunks)
        } else if self.base_options.speaker_lines && self.speakers.is_none() {
            Some(RunStep::Speakers)
        } else {
            None
        }
    }

    /// Whether the run is done. A run that is not can be resumed.
    pub fn is_finished(&self) -> bool {
        self.next_step().is_none()
    }
}

/// A step of a run that is not done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStep {
    /// Transcribing the chunks never reached or that failed.
    Chunks,
    /// Finding who speaks when: never done, or stopped while doing it.
    Speakers,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speakers {
    /// Who speaks when in the whole recording, in order of start.
    Found(Vec<SpeakerTurn>),
    /// The diarizer failed with this error: the transcript keeps no lines
    /// by speaker.
    Failed(String),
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
    /// The text's words, timed from the chunk's start: only for a run with
    /// `speaker_lines`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<TimedWord>,
}

impl From<Transcript> for TranscriptionChunkResult {
    fn from(value: Transcript) -> Self {
        Self {
            text: value.text,
            words: value.words,
        }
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
