use std::collections::HashMap;

use ndarray::{Array1, Array2, Array3};
use ort::session::Session;

use crate::shared::kernel::error::{AppError, AppResult};

use super::types::{DecoderContract, DecoderOutput, DecoderStats, IntTensorKind};

pub(crate) struct DecoderInput<'a> {
    pub decoder_joint: &'a mut Session,
    pub contract: DecoderContract,
    pub blank_id: usize,
    pub init_token_id: i32,
    pub vocab_size: usize,
    pub encoder_out: &'a Array3<f32>,
    pub encoder_len: i64,
    pub should_cancel: Option<&'a (dyn Fn() -> bool + Send + Sync)>,
}

const MAX_TOKENS_PER_FRAME: usize = 10;

pub(crate) fn greedy_decode(input: DecoderInput<'_>) -> AppResult<DecoderOutput> {
    // Encoder output is normalized to [B, T, D].
    let total_time_steps = input.encoder_out.shape()[1];
    let encoder_dim = input.contract.encoder_dim.max(1);
    let encoder_out_dim = input.encoder_out.shape()[2];
    if encoder_out_dim != encoder_dim {
        return Err(AppError::infrastructure(
            "parakeet tdt encoder output",
            format!(
                "unexpected encoder dim: got {encoder_out_dim}, expected {encoder_dim} (shape={:?})",
                input.encoder_out.shape()
            ),
        ));
    }
    let time_steps = usize::try_from(input.encoder_len)
        .ok()
        .filter(|len| *len > 0 && *len <= total_time_steps)
        .unwrap_or(total_time_steps);
    // Clamp blank id to avoid panics if we infer a smaller effective vocab later.
    let mut blank_id = input.blank_id.min(input.vocab_size.saturating_sub(1));

    let mut state_h = Array3::<f32>::zeros(input.contract.state_shape);
    let mut state_c = Array3::<f32>::zeros(input.contract.state_shape);

    let mut frame_buf = Array3::<f32>::zeros((1, encoder_dim, 1));
    let mut targets_i32 = Array2::<i32>::zeros((1, 1));
    let mut targets_i64 = Array2::<i64>::zeros((1, 1));
    let target_length_i32 = Array1::from_vec(vec![1i32]);
    let target_length_i64 = Array1::from_vec(vec![1i64]);

    let mut tokens = Vec::new();
    let mut frame_indices = Vec::new();
    let mut blank_top_count = 0usize;
    let mut non_blank_top_count_by_id: HashMap<usize, usize> = HashMap::new();
    let mut decode_steps = 0usize;
    let mut first_non_blank_step = None;
    let mut logits_len = None::<usize>;
    let mut duration_logits_len = None::<usize>;
    let mut first_step_blank_logit = None::<f32>;
    let mut first_step_best_non_blank_id = None::<usize>;
    let mut first_step_best_non_blank_logit = None::<f32>;
    let mut first_step_blank_margin = None::<f32>;

    let mut frame_idx = 0usize;
    let mut emitted_tokens = 0usize;
    let mut last_emitted_token = input.init_token_id;

    while frame_idx < time_steps {
        decode_steps = decode_steps.saturating_add(1);
        if input.should_cancel.is_some_and(|cb| cb()) {
            return Err(AppError::cancelled("transcription cancelled"));
        }

        let frame_src = input.encoder_out.slice(ndarray::s![0, frame_idx, ..]);
        let frame_dst = frame_buf.as_slice_mut().ok_or_else(|| {
            AppError::infrastructure(
                "parakeet tdt decoder input frame",
                "frame buffer not contiguous",
            )
        })?;
        if let Some(frame_src) = frame_src.as_slice() {
            frame_dst[..encoder_dim].copy_from_slice(frame_src);
        } else {
            // Some ndarray layouts can produce non-contiguous views even for 1D slices.
            // Copy via iterator as a safe fallback (still O(D) but no alloc).
            for (dst, src) in frame_dst[..encoder_dim].iter_mut().zip(frame_src.iter()) {
                *dst = *src;
            }
        }

        let frame_value = ort::value::TensorRef::from_array_view(frame_buf.view())
            .map_err(ort_error("parakeet tdt decoder input frame"))?;
        let state_h_value = ort::value::TensorRef::from_array_view(state_h.view())
            .map_err(ort_error("parakeet tdt decoder input state_h"))?;
        let state_c_value = ort::value::TensorRef::from_array_view(state_c.view())
            .map_err(ort_error("parakeet tdt decoder input state_c"))?;
        let outputs = match (
            input.contract.targets_kind,
            input.contract.target_length_kind,
        ) {
            (IntTensorKind::I64, IntTensorKind::I64) => {
                targets_i64[[0, 0]] = last_emitted_token as i64;
                let targets = ort::value::TensorRef::from_array_view(targets_i64.view())
                    .map_err(ort_error("parakeet tdt decoder input targets"))?;
                let target_length =
                    ort::value::TensorRef::from_array_view(target_length_i64.view())
                        .map_err(ort_error("parakeet tdt decoder input target_length"))?;
                input
                    .decoder_joint
                    .run(ort::inputs!(
                        "encoder_outputs" => frame_value,
                        "targets" => targets,
                        "target_length" => target_length,
                        "input_states_1" => state_h_value,
                        "input_states_2" => state_c_value,
                    ))
                    .map_err(ort_error("parakeet tdt decoder run"))?
            }
            (IntTensorKind::I64, _) => {
                targets_i64[[0, 0]] = last_emitted_token as i64;
                let targets = ort::value::TensorRef::from_array_view(targets_i64.view())
                    .map_err(ort_error("parakeet tdt decoder input targets"))?;
                let target_length =
                    ort::value::TensorRef::from_array_view(target_length_i32.view())
                        .map_err(ort_error("parakeet tdt decoder input target_length"))?;
                input
                    .decoder_joint
                    .run(ort::inputs!(
                        "encoder_outputs" => frame_value,
                        "targets" => targets,
                        "target_length" => target_length,
                        "input_states_1" => state_h_value,
                        "input_states_2" => state_c_value,
                    ))
                    .map_err(ort_error("parakeet tdt decoder run"))?
            }
            (_, IntTensorKind::I64) => {
                targets_i32[[0, 0]] = last_emitted_token;
                let targets = ort::value::TensorRef::from_array_view(targets_i32.view())
                    .map_err(ort_error("parakeet tdt decoder input targets"))?;
                let target_length =
                    ort::value::TensorRef::from_array_view(target_length_i64.view())
                        .map_err(ort_error("parakeet tdt decoder input target_length"))?;
                input
                    .decoder_joint
                    .run(ort::inputs!(
                        "encoder_outputs" => frame_value,
                        "targets" => targets,
                        "target_length" => target_length,
                        "input_states_1" => state_h_value,
                        "input_states_2" => state_c_value,
                    ))
                    .map_err(ort_error("parakeet tdt decoder run"))?
            }
            _ => {
                targets_i32[[0, 0]] = last_emitted_token;
                let targets = ort::value::TensorRef::from_array_view(targets_i32.view())
                    .map_err(ort_error("parakeet tdt decoder input targets"))?;
                let target_length =
                    ort::value::TensorRef::from_array_view(target_length_i32.view())
                        .map_err(ort_error("parakeet tdt decoder input target_length"))?;
                input
                    .decoder_joint
                    .run(ort::inputs!(
                        "encoder_outputs" => frame_value,
                        "targets" => targets,
                        "target_length" => target_length,
                        "input_states_1" => state_h_value,
                        "input_states_2" => state_c_value,
                    ))
                    .map_err(ort_error("parakeet tdt decoder run"))?
            }
        };

        let logits = outputs.get("outputs").ok_or_else(|| {
            AppError::infrastructure("parakeet tdt decoder output", "missing `outputs`")
        })?;
        let (_, logits_data) = logits
            .try_extract_tensor::<f32>()
            .map_err(ort_error("parakeet tdt decoder extract logits"))?;

        if logits_len.is_none() {
            logits_len = Some(logits_data.len());
        }

        if logits_data.len() < input.vocab_size {
            return Err(AppError::infrastructure(
                "parakeet tdt decoder output",
                format!(
                    "logits too short: {} < vocab_size {}",
                    logits_data.len(),
                    input.vocab_size
                ),
            ));
        }

        // parakeet-rs assumes TDT outputs `vocab + 5 durations`. If we don't match, try a safe fallback.
        const DURATION_COUNT: usize = 5;
        let logits_len = logits_data.len();
        let (effective_vocab, duration_offset) = if logits_len >= input.vocab_size + DURATION_COUNT
        {
            (input.vocab_size, input.vocab_size)
        } else if input.vocab_size > 0 && logits_len >= (input.vocab_size - 1) + DURATION_COUNT {
            (input.vocab_size - 1, input.vocab_size - 1)
        } else {
            (input.vocab_size, input.vocab_size)
        };
        blank_id = blank_id.min(effective_vocab.saturating_sub(1));

        if duration_logits_len.is_none() {
            duration_logits_len = Some(logits_len.saturating_sub(duration_offset));
        }

        if first_step_blank_logit.is_none() && blank_id < effective_vocab {
            let blank_logit = logits_data[blank_id];
            let mut best_id = None::<usize>;
            let mut best_logit = f32::NEG_INFINITY;
            for (i, &v) in logits_data[..effective_vocab].iter().enumerate() {
                if i == blank_id {
                    continue;
                }
                if v > best_logit {
                    best_logit = v;
                    best_id = Some(i);
                }
            }
            first_step_blank_logit = Some(blank_logit);
            first_step_best_non_blank_id = best_id;
            if best_id.is_some() {
                first_step_best_non_blank_logit = Some(best_logit);
                first_step_blank_margin = Some(blank_logit - best_logit);
            }
        }

        let token_id = argmax(&logits_data[..effective_vocab]).unwrap_or(blank_id);
        let duration_step = argmax(&logits_data[duration_offset..]).unwrap_or(0);

        if token_id == blank_id {
            blank_top_count = blank_top_count.saturating_add(1);
        } else {
            if first_non_blank_step.is_none() {
                first_non_blank_step = Some(decode_steps.saturating_sub(1));
            }
            let count = non_blank_top_count_by_id.entry(token_id).or_insert(0);
            *count = count.saturating_add(1);
        }

        if token_id != blank_id {
            if let Some(v) = outputs.get("output_states_1") {
                state_h = extract_state(v, "parakeet tdt decoder output state_h")?;
            }
            if let Some(v) = outputs.get("output_states_2") {
                state_c = extract_state(v, "parakeet tdt decoder output state_c")?;
            }
            tokens.push(token_id);
            frame_indices.push(frame_idx);
            last_emitted_token = token_id as i32;
            emitted_tokens = emitted_tokens.saturating_add(1);
        }

        if duration_step > 0 {
            frame_idx = frame_idx.saturating_add(duration_step);
            emitted_tokens = 0;
        } else if token_id == blank_id || emitted_tokens >= MAX_TOKENS_PER_FRAME {
            frame_idx = frame_idx.saturating_add(1);
            emitted_tokens = 0;
        }
    }

    let (top_non_blank_id, top_non_blank_count) = non_blank_top_count_by_id
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(id, count)| (Some(id), count))
        .unwrap_or((None, 0));

    Ok(DecoderOutput {
        tokens,
        frame_indices,
        stats: DecoderStats {
            decode_time_steps: time_steps,
            decode_steps,
            logits_len: logits_len.unwrap_or(0),
            duration_logits_len: duration_logits_len.unwrap_or(0),
            first_step_blank_logit,
            first_step_best_non_blank_id,
            first_step_best_non_blank_logit,
            first_step_blank_margin,
            blank_top_count,
            top_non_blank_id,
            top_non_blank_count,
            first_non_blank_step,
        },
    })
}

fn extract_state(value: &ort::value::Value, op: &'static str) -> AppResult<Array3<f32>> {
    let (shape, data) = value.try_extract_tensor::<f32>().map_err(ort_error(op))?;
    let dims = shape.as_ref();
    if dims.len() != 3 {
        return Err(AppError::infrastructure(
            op,
            format!("expected 3D state tensor, got {dims:?}"),
        ));
    }
    Array3::from_shape_vec(
        (dims[0] as usize, dims[1] as usize, dims[2] as usize),
        data.to_vec(),
    )
    .map_err(|e| AppError::infrastructure(op, e.to_string()))
}

fn argmax(values: &[f32]) -> Option<usize> {
    values
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(idx, _)| idx)
}

fn ort_error(op: &'static str) -> impl Fn(ort::Error) -> AppError {
    move |e| AppError::infrastructure(op, e.to_string())
}
