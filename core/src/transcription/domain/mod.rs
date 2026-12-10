use serde::{Deserialize, Serialize};

mod detector_level;
mod errors;
mod events;
mod merge_chunks;
mod model_catalog;
mod run_plan;
mod run_state;
mod runs;
mod transcript_filters;

pub use detector_level::at_detector_level;
pub use errors::{ModelError, RunError};
pub use events::{EngineWarning, TranscriptionEvent};
pub use merge_chunks::{join_texts, merge_chunks};
pub use model_catalog::{
    CATALOG, CatalogFile, CatalogItem, HashedFile, catalog_file, catalog_sizes, match_files,
    model_files,
};
pub use run_plan::{
    RUN_STATE_SCHEMA_VERSION, compute_chunk_plan, final_text_if_complete, halving_point,
    new_run_state,
};
pub use run_state::{
    ChunkRunState, ChunkStatus, TranscriptionChunkResult, TranscriptionRunState,
    TranscriptionRunWavRef, chunk_number,
};
pub use runs::{
    KEEP_RECENT_RUNS, RUN_LIST_LIMIT, TranscriptionRunListItem, checkpoint_is_recoverable,
    final_text_path,
};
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
}

impl Default for TranscriptionOptions {
    fn default() -> Self {
        Self {
            model: TranscriptionModel::default(),
            language: DEFAULT_LANGUAGE.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transcript {
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(model: TranscriptionModel) -> TranscriptionOptions {
        TranscriptionOptions {
            model,
            language: "en".into(),
        }
    }

    #[test]
    fn options_are_saved_by_name() {
        let saved = serde_json::to_value(options(TranscriptionModel::CohereNano)).unwrap();

        assert_eq!(saved["model"], "cohere_nano");
        assert_eq!(saved["language"], "en");
        assert_eq!(
            serde_json::from_value::<TranscriptionOptions>(saved).unwrap(),
            options(TranscriptionModel::CohereNano)
        );
    }
}
