use serde::{Deserialize, Serialize};

mod detector_level;
mod errors;
mod events;
mod merge_chunks;
mod model_catalog;
mod run_plan;
mod run_state;
mod runs;
mod speaker_lines;
mod transcript_filters;

pub use detector_level::at_detector_level;
pub use errors::{ModelError, RunError};
pub use events::{EngineWarning, TranscriptionEvent};
pub use merge_chunks::{join_texts, merge_chunks};
pub use model_catalog::{
    CatalogFile, CatalogItem, HashedFile, RunFiles, catalog_file, catalog_models, catalog_sizes,
    match_files, run_files,
};
pub use run_plan::{
    RUN_STATE_SCHEMA_VERSION, compute_chunk_plan, final_text_if_complete, halving_point,
    new_run_state,
};
pub use run_state::{
    ChunkRunState, ChunkStatus, RunStep, Speakers, TranscriptionChunkResult, TranscriptionRunState,
    TranscriptionRunWavRef, chunk_number,
};
pub use runs::{
    KEEP_RECENT_RUNS, REPLACED_RUNS_DIR, RUN_LIST_LIMIT, TranscriptionRunListItem,
    checkpoint_is_recoverable, final_text_path,
};
pub use speaker_lines::{LineWord, SpeakerTurn, speaker_lines};
pub use transcript_filters::{filter_transcript, without_loop};

/// The models Qaptar runs, both Cohere Transcribe 2. `Cohere` is the
/// default: more accurate, and about three times slower than `CohereNano`.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum TranscriptionModel {
    #[default]
    Cohere,
    CohereNano,
}

/// The languages a run can name: every one Cohere transcribes, by ISO code.
pub const LANGUAGES: [&str; 14] = [
    "it", "en", "fr", "de", "es", "pt", "nl", "pl", "el", "ar", "ja", "zh", "vi", "ko",
];

pub const DEFAULT_LANGUAGE: &str = "it";

/// What a run is transcribed with: the user chooses these, and the code
/// decides everything else for each model.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TranscriptionOptions {
    pub model: TranscriptionModel,
    /// One of [`LANGUAGES`].
    pub language: String,
    /// Whether the transcript starts a line, with an em dash, wherever the
    /// speaker changes. Off by default: it downloads and runs a second model.
    pub speaker_lines: bool,
}

impl Default for TranscriptionOptions {
    fn default() -> Self {
        Self {
            model: TranscriptionModel::default(),
            language: DEFAULT_LANGUAGE.to_string(),
            speaker_lines: false,
        }
    }
}

/// What the model wrote for some audio.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Transcript {
    pub text: String,
    /// The text's words with when they were said, in the audio the model
    /// heard: only when the run asked for them, and none when the model
    /// could not time them.
    pub words: Vec<TimedWord>,
}

impl From<String> for Transcript {
    fn from(text: String) -> Self {
        Self {
            text,
            words: Vec::new(),
        }
    }
}

impl From<&str> for Transcript {
    fn from(text: &str) -> Self {
        Self::from(text.to_string())
    }
}

/// A word of a transcript and when it was said, in milliseconds from the
/// start of the audio the model heard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimedWord {
    pub start_ms: u32,
    pub end_ms: u32,
    pub text: String,
}

impl TimedWord {
    /// The word said `offset_ms` later.
    pub fn later_by(self, offset_ms: u32) -> Self {
        let (start_ms, end_ms) = self.span_later_by(offset_ms);
        Self {
            start_ms,
            end_ms,
            ..self
        }
    }

    /// When the word starts and ends, `offset_ms` later.
    pub fn span_later_by(&self, offset_ms: u32) -> (u32, u32) {
        (
            self.start_ms.saturating_add(offset_ms),
            self.end_ms.saturating_add(offset_ms),
        )
    }
}

/// When sample `sample` of audio at `sample_rate_hz` is heard, in
/// milliseconds from the start of the audio.
pub fn ms_at_sample(sample: u64, sample_rate_hz: u32) -> u32 {
    u32::try_from(sample * 1000 / u64::from(sample_rate_hz.max(1))).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(model: TranscriptionModel) -> TranscriptionOptions {
        TranscriptionOptions {
            model,
            language: "en".into(),
            speaker_lines: true,
        }
    }

    #[test]
    fn options_are_saved_by_name() {
        let saved = serde_json::to_value(options(TranscriptionModel::CohereNano)).unwrap();

        assert_eq!(saved["model"], "cohere_nano");
        assert_eq!(saved["language"], "en");
        assert_eq!(saved["speaker_lines"], true);
        assert_eq!(
            serde_json::from_value::<TranscriptionOptions>(saved).unwrap(),
            options(TranscriptionModel::CohereNano)
        );
    }

    #[test]
    fn a_word_said_later_moves_both_ends() {
        let word = TimedWord {
            start_ms: 100,
            end_ms: 350,
            text: "Sì,".into(),
        };

        let later = word.later_by(15_000);

        assert_eq!((later.start_ms, later.end_ms), (15_100, 15_350));
        assert_eq!(later.text, "Sì,");
    }

    #[test]
    fn a_sample_is_heard_at_its_millisecond_from_the_start() {
        assert_eq!(ms_at_sample(0, 16_000), 0);
        assert_eq!(ms_at_sample(16_000, 16_000), 1_000);
        assert_eq!(ms_at_sample(44_099, 44_100), 999, "rounds down");
        assert_eq!(ms_at_sample(u64::MAX / 1000, 1), u32::MAX, "saturates");
    }
}
