use serde::{Deserialize, Serialize};

mod errors;
mod events;
mod hardware;
mod merge_timestamped_chunks;
mod parakeet_choice;
mod run_plan;
mod run_state;
mod runs;
mod supported_models;

pub use errors::RunError;
pub use events::TranscriptionEvent;
pub use hardware::{ArchKind, HardwareCapabilities, OsKind};
pub use merge_timestamped_chunks::merge_timestamped_chunks;
pub use parakeet_choice::{resolve_parakeet_choice, ParakeetChoiceReason, ResolvedParakeetChoice};
pub use run_plan::{
    apply_options_patch, compute_chunk_plan, final_text_if_complete, new_run_state,
    validate_override_patch, DEFAULT_MAX_NEW_TOKENS, RUN_STATE_SCHEMA_VERSION,
};
pub use run_state::{
    ChunkRunState, ChunkStatus, TranscriptionChunkResult, TranscriptionRunChunking,
    TranscriptionRunState, TranscriptionRunWavRef,
};
pub use runs::{
    checkpoint_is_recoverable, final_text_path, TranscriptionRunListItem, KEEP_RECENT_RUNS,
    RUN_LIST_LIMIT,
};
pub use supported_models::{
    is_supported_transcription_model, is_supported_transcription_repo_id,
    lookup_supported_transcription_model, lookup_supported_transcription_model_by_repo_id,
    supported_transcription_models, SupportedTranscriptionModelDef, TranscriptionModelKind,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TranscriptionOptions {
    pub model: ModelRef,
    pub language: Option<String>,
    pub return_timestamps: bool,
    #[serde(default = "default_max_new_tokens")]
    pub max_new_tokens: usize,
    /// Best-effort CPU limit for ORT sessions. 0 means "ORT default".
    #[serde(default)]
    pub cpu_threads: u16,
    #[serde(default)]
    pub parakeet_tdt: ParakeetTdtTuning,
}

fn default_max_new_tokens() -> usize {
    256
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TranscriptionOptionsPatch {
    pub model: Option<ModelRefPatch>,
    pub language: Option<Option<String>>,
    pub return_timestamps: Option<bool>,
    pub max_new_tokens: Option<usize>,
    pub parakeet_tdt: Option<ParakeetTdtTuningPatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ParakeetTdtTuning {
    #[serde(default)]
    pub skip_low_level: SkipLowLevelAudio,
    #[serde(default = "default_drop_punct_only")]
    pub drop_punct_only: bool,
    #[serde(default)]
    pub encoder_backend: ParakeetEncoderBackend,
    #[serde(default)]
    pub precision_override: ParakeetPrecisionOverride,
}

fn default_drop_punct_only() -> bool {
    true
}

impl Default for ParakeetTdtTuning {
    fn default() -> Self {
        Self {
            skip_low_level: SkipLowLevelAudio::default(),
            drop_punct_only: default_drop_punct_only(),
            encoder_backend: ParakeetEncoderBackend::default(),
            precision_override: ParakeetPrecisionOverride::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ParakeetTdtTuningPatch {
    pub skip_low_level: Option<SkipLowLevelAudioPatch>,
    pub drop_punct_only: Option<bool>,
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

/// User-facing override for the encoder precision selection.
/// `Auto` lets the policy decide based on detected hardware.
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SkipLowLevelAudio {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_rms_threshold")]
    pub rms_threshold: f32,
    #[serde(default = "default_peak_abs_threshold")]
    pub peak_abs_threshold: f32,
}

fn default_rms_threshold() -> f32 {
    0.004
}

fn default_peak_abs_threshold() -> f32 {
    0.02
}

impl Default for SkipLowLevelAudio {
    fn default() -> Self {
        Self {
            enabled: false,
            rms_threshold: default_rms_threshold(),
            peak_abs_threshold: default_peak_abs_threshold(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SkipLowLevelAudioPatch {
    pub enabled: Option<bool>,
    pub rms_threshold: Option<f32>,
    pub peak_abs_threshold: Option<f32>,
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
