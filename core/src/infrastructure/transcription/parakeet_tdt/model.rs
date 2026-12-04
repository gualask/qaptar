use crate::features::transcription::domain::ParakeetEncoderBackend;
use crate::features::transcription::ports::ResolvedParakeetTdtModel;
use crate::shared::kernel::error::{AppError, AppResult};

use super::decoder::{greedy_decode, DecoderInput};
use super::encoder::run_encoder;
use super::types::{
    DecodeStats, DecodeTokensOutput, DecoderContract, IntTensorKind, LoadedParakeetTdtModel,
};
use super::vocab::Vocabulary;
use crate::infrastructure::transcription::ort_session::{
    create_cpu_session_builder_limited, create_default_session_builder_limited, load_session,
};
use ort::value::{TensorElementType, ValueType};

pub(crate) fn load_model(
    model: &ResolvedParakeetTdtModel,
    encoder_backend: ParakeetEncoderBackend,
    cpu_threads: u16,
) -> AppResult<LoadedParakeetTdtModel> {
    let vocab = Vocabulary::from_file(&model.vocab_txt_path)?;
    let encoder_builder = match encoder_backend {
        ParakeetEncoderBackend::CpuOnly => create_cpu_session_builder_limited(cpu_threads)?,
        ParakeetEncoderBackend::Auto => create_default_session_builder_limited(cpu_threads)?,
    };
    let decoder_builder = create_cpu_session_builder_limited(cpu_threads)?;

    let encoder = load_session(&encoder_builder, &model.encoder_model_path)
        .map_err(|e| AppError::infrastructure("parakeet tdt load encoder", e.to_string()))?;
    let decoder_joint = load_session(&decoder_builder, &model.decoder_joint_model_path)
        .map_err(|e| AppError::infrastructure("parakeet tdt load decoder_joint", e.to_string()))?;
    let decoder_contract = inspect_decoder_contract(&decoder_joint);

    Ok(LoadedParakeetTdtModel {
        encoder,
        decoder_joint,
        decoder_contract,
        vocab,
    })
}

impl LoadedParakeetTdtModel {
    pub(crate) fn decode_tokens(
        &mut self,
        audio_16khz_mono_f32: &[f32],
        should_cancel: Option<&(dyn Fn() -> bool + Send + Sync)>,
    ) -> AppResult<DecodeTokensOutput> {
        let start = std::time::Instant::now();
        let audio = audio_16khz_mono_f32;

        let t0 = std::time::Instant::now();
        let features = super::audio::extract_tdt_features(audio)?;
        let feat_ms = t0.elapsed().as_millis();

        let features_len = (audio.len() / super::audio::HOP_LENGTH) as i64;
        let max_frames = features.shape()[0] as i64;
        let encoder_input_len = features_len.max(1).min(max_frames.max(1));
        let t1 = std::time::Instant::now();
        let encoder = run_encoder(
            &mut self.encoder,
            features,
            encoder_input_len,
            self.decoder_contract.encoder_dim,
        )?;
        let enc_ms = t1.elapsed().as_millis();

        let vocab_size = self.vocab.size();
        let blank_id = self.vocab.blank_id().min(vocab_size.saturating_sub(1));
        // Keep TDT decoding aligned with parakeet-rs/reference: seed predictor with blank.
        // Avoid caching alternate seeds (e.g. <|startoftranscript|>) because it can mask
        // upstream preprocessing issues and make decoding non-deterministic across runs.
        let init_token_id = blank_id as i32;
        let decoded = greedy_decode(DecoderInput {
            decoder_joint: &mut self.decoder_joint,
            contract: self.decoder_contract,
            blank_id,
            init_token_id,
            vocab_size,
            encoder_out: &encoder.out,
            encoder_len: encoder.len,
            should_cancel,
        })?;
        let dec_ms = start.elapsed().as_millis().saturating_sub(feat_ms + enc_ms);

        if crate::shared::kernel::diagnostic::debug_log::is_enabled() {
            // Coarse perf profiling for blind Windows testing.
            let total_ms = start.elapsed().as_millis();
            let total_s = total_ms.to_string();
            let feat_s = feat_ms.to_string();
            let enc_s = enc_ms.to_string();
            let dec_s = dec_ms.to_string();
            crate::shared::kernel::diagnostic::debug_log::event(
                "info",
                "parakeet",
                "timings_ms",
                &[
                    ("total", &total_s),
                    ("features", &feat_s),
                    ("encoder", &enc_s),
                    ("decoder", &dec_s),
                ],
            );
        }

        Ok(DecodeTokensOutput {
            tokens: decoded.tokens,
            frame_indices: decoded.frame_indices,
            features_len,
            encoder_input_len,
            encoder_len: encoder.len,
            stats: DecodeStats {
                decoder_contract: self.decoder_contract,
                vocab_size,
                blank_id,
                init_token_id,
                decode_time_steps: decoded.stats.decode_time_steps,
                decode_steps: decoded.stats.decode_steps,
                logits_len: decoded.stats.logits_len,
                duration_logits_len: decoded.stats.duration_logits_len,
                first_step_blank_logit: decoded.stats.first_step_blank_logit,
                first_step_best_non_blank_id: decoded.stats.first_step_best_non_blank_id,
                first_step_best_non_blank_logit: decoded.stats.first_step_best_non_blank_logit,
                first_step_blank_margin: decoded.stats.first_step_blank_margin,
                blank_top_count: decoded.stats.blank_top_count,
                top_non_blank_id: decoded.stats.top_non_blank_id,
                top_non_blank_count: decoded.stats.top_non_blank_count,
                first_non_blank_step: decoded.stats.first_non_blank_step,
                encoder_meta: encoder.meta,
            },
        })
    }
}

fn inspect_decoder_contract(session: &ort::session::Session) -> DecoderContract {
    let mut targets_kind = IntTensorKind::I32;
    let mut target_length_kind = IntTensorKind::I32;
    let mut state_shape = (2usize, 1usize, 640usize);
    let mut encoder_dim = 1024usize;

    for input in session.inputs() {
        let name = input.name();
        let ValueType::Tensor { ty, shape, .. } = input.dtype() else {
            continue;
        };

        if name == "encoder_outputs" && shape.len() == 3 {
            // Decoder expects per-frame tensor shaped (B, D, 1). So D is axis 1.
            if shape[1] > 0 {
                encoder_dim = (shape[1] as usize).max(1);
            }
            continue;
        }

        if name == "targets" {
            targets_kind = match ty {
                TensorElementType::Int64 => IntTensorKind::I64,
                _ => IntTensorKind::I32,
            };
            continue;
        }

        if name == "target_length" {
            target_length_kind = match ty {
                TensorElementType::Int64 => IntTensorKind::I64,
                _ => IntTensorKind::I32,
            };
            continue;
        }

        if name == "input_states_1" && shape.len() == 3 {
            let layers = if shape[0] > 0 {
                shape[0] as usize
            } else {
                2usize
            };
            let batch = if shape[1] > 0 {
                shape[1] as usize
            } else {
                1usize
            };
            let hidden = if shape[2] > 0 {
                shape[2] as usize
            } else {
                640usize
            };
            state_shape = (layers.max(1), batch.max(1), hidden.max(1));
        }
    }

    DecoderContract {
        targets_kind,
        target_length_kind,
        state_shape,
        encoder_dim,
    }
}
