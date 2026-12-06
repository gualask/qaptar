use serde::{Deserialize, Serialize};

mod errors;
mod events;
mod hardware;
mod merge_timestamped_chunks;
mod model_catalog;
mod parakeet_choice;
mod run_plan;
mod run_state;
mod runs;
mod stored_options;
mod transcript_filters;

pub use errors::{ModelError, RunError};
pub use events::TranscriptionEvent;
pub use hardware::{ArchKind, HardwareCapabilities, OsKind};
pub use merge_timestamped_chunks::merge_timestamped_chunks;
pub use model_catalog::{
    CatalogFile, HashedFile, MODEL_COMMIT, MODEL_REPO_ID, MODEL_VARIANTS, ModelFileRole,
    ModelVariant, ParakeetModelFiles, catalog_sizes, is_catalog_model, match_variants,
    model_variant,
};
pub use parakeet_choice::{ParakeetChoiceReason, ResolvedParakeetChoice, resolve_parakeet_choice};
pub use run_plan::{
    DEFAULT_MAX_NEW_TOKENS, RUN_STATE_SCHEMA_VERSION, apply_options_patch, compute_chunk_plan,
    final_text_if_complete, new_run_state, validate_override_patch,
};
pub use run_state::{
    ChunkRunState, ChunkStatus, TranscriptionChunkResult, TranscriptionRunChunking,
    TranscriptionRunState, TranscriptionRunWavRef,
};
pub use runs::{
    KEEP_RECENT_RUNS, RUN_LIST_LIMIT, TranscriptionRunListItem, checkpoint_is_recoverable,
    final_text_path,
};
pub use transcript_filters::{
    SkipLowLevelAudio, SkipLowLevelAudioPatch, TranscriptFilters, TranscriptFiltersPatch,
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

/// Checkpoints keep these in the layout of
/// [`StoredOptions`](stored_options::StoredOptions).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    from = "stored_options::StoredOptions",
    into = "stored_options::StoredOptions"
)]
pub struct TranscriptionOptions {
    pub model: ModelRef,
    pub language: Option<String>,
    pub return_timestamps: bool,
    pub max_new_tokens: usize,
    /// Best-effort CPU limit for ORT sessions. 0 means "ORT default".
    pub cpu_threads: u16,
    pub filters: TranscriptFilters,
    pub parakeet_tdt: ParakeetTdtTuning,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(
    from = "stored_options::StoredOptionsPatch",
    into = "stored_options::StoredOptionsPatch"
)]
pub struct TranscriptionOptionsPatch {
    pub model: Option<ModelRefPatch>,
    pub language: Option<Option<String>>,
    pub return_timestamps: Option<bool>,
    pub max_new_tokens: Option<usize>,
    pub filters: Option<TranscriptFiltersPatch>,
    pub parakeet_tdt: Option<ParakeetTdtTuningPatch>,
}

/// What only Parakeet has.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParakeetTdtTuning {
    pub encoder_backend: ParakeetEncoderBackend,
    pub precision_override: ParakeetPrecisionOverride,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParakeetTdtTuningPatch {
    pub encoder_backend: Option<ParakeetEncoderBackend>,
    pub precision_override: Option<ParakeetPrecisionOverride>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ParakeetEncoderBackend {
    #[default]
    Auto,
    CpuOnly,
}

/// The encoder precision a run uses. `Auto`, which let the hardware decide,
/// is no longer offered but stays readable: checkpoints keep it, and a run
/// resumed with it picks the variant it picked before.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ParakeetPrecisionOverride {
    #[default]
    Auto,
    Quality,
    Balanced,
}

/// Concrete precision after the policy resolves user intent + hardware.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ParakeetResolvedPrecision {
    /// Encoder FP32, decoder_joint FP32.
    Quality,
    /// Encoder INT8, decoder_joint FP32.
    Balanced,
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
