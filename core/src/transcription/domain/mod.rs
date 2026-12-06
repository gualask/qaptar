use serde::{Deserialize, Serialize};

mod errors;
mod events;
mod merge_chunks;
mod model_catalog;
mod run_plan;
mod run_state;
mod runs;
mod transcript_filters;

pub use errors::{ModelError, RunError};
pub use events::{EngineWarning, TranscriptionEvent};
pub use merge_chunks::merge_chunks;
pub use model_catalog::{
    CATALOG, CatalogModel, HashedFile, catalog_model, catalog_sizes, match_models,
};
pub use run_plan::{
    RUN_STATE_SCHEMA_VERSION, compute_chunk_plan, final_text_if_complete, new_run_state,
};
pub use run_state::{
    ChunkRunState, ChunkStatus, TranscriptionChunkResult, TranscriptionRunChunking,
    TranscriptionRunState, TranscriptionRunWavRef,
};
pub use runs::{
    KEEP_RECENT_RUNS, RUN_LIST_LIMIT, TranscriptionRunListItem, checkpoint_is_recoverable,
    final_text_path,
};
pub use transcript_filters::{SkipLowLevelAudio, TranscriptFilters};

/// The models Qaptar runs. Cohere is the default: more accurate, and about
/// three times slower than Parakeet.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum TranscriptionModel {
    #[default]
    Cohere,
    Parakeet,
}

impl TranscriptionModel {
    pub const ALL: [Self; 2] = [Self::Cohere, Self::Parakeet];

    /// Whether the model tells the language itself, and so takes no hint.
    pub fn detects_language(self) -> bool {
        matches!(self, Self::Parakeet)
    }

    /// Whether the model gives each word's time.
    pub fn has_word_timestamps(self) -> bool {
        matches!(self, Self::Parakeet)
    }
}

/// The languages a run can name: every one Cohere transcribes, by ISO code.
pub const LANGUAGES: [&str; 14] = [
    "it", "en", "fr", "de", "es", "pt", "nl", "pl", "el", "ar", "ja", "zh", "vi", "ko",
];

pub const DEFAULT_LANGUAGE: &str = "it";

/// Where the model computes.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ComputeBackend {
    /// The GPU when there is one, else the CPU.
    #[default]
    Auto,
    CpuOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TranscriptionOptions {
    pub model: TranscriptionModel,
    /// One of [`LANGUAGES`].
    pub language: String,
    /// CPU threads; 0 lets the engine choose.
    pub cpu_threads: u16,
    pub backend: ComputeBackend,
    pub filters: TranscriptFilters,
}

impl Default for TranscriptionOptions {
    fn default() -> Self {
        Self {
            model: TranscriptionModel::default(),
            language: DEFAULT_LANGUAGE.to_string(),
            cpu_threads: 0,
            backend: ComputeBackend::default(),
            filters: TranscriptFilters::default(),
        }
    }
}

impl TranscriptionOptions {
    /// The language to tell the model, when it does not detect it itself.
    pub fn language_hint(&self) -> Option<&str> {
        (!self.model.detects_language()).then_some(self.language.as_str())
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn options(model: TranscriptionModel) -> TranscriptionOptions {
        TranscriptionOptions {
            model,
            language: "en".into(),
            ..TranscriptionOptions::default()
        }
    }

    #[test]
    fn only_a_model_that_cannot_tell_the_language_gets_it() {
        assert_eq!(
            options(TranscriptionModel::Cohere).language_hint(),
            Some("en")
        );
        assert_eq!(options(TranscriptionModel::Parakeet).language_hint(), None);
    }

    #[test]
    fn options_are_saved_by_name() {
        let saved = serde_json::to_value(options(TranscriptionModel::Parakeet)).unwrap();

        assert_eq!(saved["model"], "parakeet");
        assert_eq!(saved["backend"], "auto");
        assert_eq!(
            serde_json::from_value::<TranscriptionOptions>(saved).unwrap(),
            options(TranscriptionModel::Parakeet)
        );
    }
}
