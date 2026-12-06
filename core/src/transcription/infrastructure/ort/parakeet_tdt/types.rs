use ndarray::Array3;
use ort::session::Session;

use super::vocab::Vocabulary;

pub(crate) struct LoadedParakeetTdtModel {
    /// Turns audio into the encoder's features, on the CPU.
    pub preprocessor: Session,
    pub encoder: Session,
    pub decoder_joint: Session,
    pub decoder_contract: DecoderContract,
    pub vocab: Vocabulary,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct EncoderMeta {
    pub raw_shape: (usize, usize, usize),
    pub normalized_shape: (usize, usize, usize),
    pub transposed: bool,
}

pub(crate) struct EncoderOutput {
    pub out: Array3<f32>,
    pub len: i64,
    pub meta: EncoderMeta,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DecoderStats {
    pub decode_time_steps: usize,
    pub decode_steps: usize,
    pub logits_len: usize,
    pub duration_logits_len: usize,
    pub first_step_blank_logit: Option<f32>,
    pub first_step_best_non_blank_id: Option<usize>,
    pub first_step_best_non_blank_logit: Option<f32>,
    pub first_step_blank_margin: Option<f32>,
    pub blank_top_count: usize,
    pub top_non_blank_id: Option<usize>,
    pub top_non_blank_count: usize,
    pub first_non_blank_step: Option<usize>,
}

pub(crate) struct DecoderOutput {
    pub tokens: Vec<usize>,
    pub frame_indices: Vec<usize>,
    pub stats: DecoderStats,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DecodeStats {
    pub decoder_contract: DecoderContract,
    pub vocab_size: usize,
    pub blank_id: usize,
    pub init_token_id: i32,
    pub decode_time_steps: usize,
    pub decode_steps: usize,
    pub logits_len: usize,
    pub duration_logits_len: usize,
    pub first_step_blank_logit: Option<f32>,
    pub first_step_best_non_blank_id: Option<usize>,
    pub first_step_best_non_blank_logit: Option<f32>,
    pub first_step_blank_margin: Option<f32>,
    pub blank_top_count: usize,
    pub top_non_blank_id: Option<usize>,
    pub top_non_blank_count: usize,
    pub first_non_blank_step: Option<usize>,
    pub encoder_meta: EncoderMeta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IntTensorKind {
    I32,
    I64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DecoderContract {
    pub targets_kind: IntTensorKind,
    pub target_length_kind: IntTensorKind,
    pub state_shape: (usize, usize, usize),
    pub encoder_dim: usize,
}

pub(crate) struct DecodeTokensOutput {
    pub tokens: Vec<usize>,
    pub frame_indices: Vec<usize>,
    pub features_len: i64,
    pub encoder_len: i64,
    pub stats: DecodeStats,
}
