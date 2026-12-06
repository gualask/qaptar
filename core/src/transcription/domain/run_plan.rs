use crate::shared::kernel::error::{AppError, AppResult};

use super::{
    ChunkRunState, ChunkStatus, TranscriptionOptions, TranscriptionOptionsPatch,
    TranscriptionRunChunking, TranscriptionRunState, TranscriptionRunWavRef,
    merge_timestamped_chunks,
};

/// The token budget of one chunk when the user sets none.
pub const DEFAULT_MAX_NEW_TOKENS: usize = 256;

/// Checkpoints with another schema version are refused, not migrated.
pub const RUN_STATE_SCHEMA_VERSION: u32 = 1;

pub fn validate_override_patch(patch: &TranscriptionOptionsPatch) -> AppResult<()> {
    if let Some(model) = patch.model.as_ref() {
        if let Some(repo_id) = model.repo_id.as_ref() {
            if repo_id.trim().is_empty() {
                return Err(AppError::invalid_input(
                    "override patch model.repo_id must not be empty",
                ));
            }
        }
    }
    if patch.max_new_tokens == Some(0) {
        return Err(AppError::invalid_input(
            "override patch max_new_tokens must be > 0",
        ));
    }
    if let Some(parakeet) = patch.parakeet_tdt.as_ref() {
        if let Some(skip) = parakeet.skip_low_level.as_ref() {
            if let Some(v) = skip.rms_threshold {
                if !v.is_finite() || v < 0.0 {
                    return Err(AppError::invalid_input(
                        "override patch parakeet_tdt.skip_low_level.rms_threshold must be >= 0",
                    ));
                }
            }
            if let Some(v) = skip.peak_abs_threshold {
                if !v.is_finite() || v < 0.0 {
                    return Err(AppError::invalid_input(
                        "override patch parakeet_tdt.skip_low_level.peak_abs_threshold must be >= 0",
                    ));
                }
            }
        }
    }
    Ok(())
}

pub fn apply_options_patch(
    base: &TranscriptionOptions,
    patch: &TranscriptionOptionsPatch,
) -> AppResult<TranscriptionOptions> {
    validate_override_patch(patch)?;

    let mut out = base.clone();

    if let Some(model_patch) = patch.model.as_ref() {
        if let Some(repo_id) = model_patch.repo_id.as_ref() {
            out.model.repo_id = repo_id.clone();
        }
        if let Some(revision_patch) = model_patch.revision.as_ref() {
            out.model.revision = revision_patch.clone();
        }
    }

    if let Some(language_patch) = patch.language.as_ref() {
        out.language = language_patch.clone();
    }

    if let Some(return_timestamps) = patch.return_timestamps {
        out.return_timestamps = return_timestamps;
    }

    if let Some(max_new_tokens) = patch.max_new_tokens {
        out.max_new_tokens = max_new_tokens;
    }

    if let Some(parakeet_patch) = patch.parakeet_tdt.as_ref() {
        if let Some(skip_patch) = parakeet_patch.skip_low_level.as_ref() {
            if let Some(enabled) = skip_patch.enabled {
                out.parakeet_tdt.skip_low_level.enabled = enabled;
            }
            if let Some(v) = skip_patch.rms_threshold {
                out.parakeet_tdt.skip_low_level.rms_threshold = v.max(0.0);
            }
            if let Some(v) = skip_patch.peak_abs_threshold {
                out.parakeet_tdt.skip_low_level.peak_abs_threshold = v.max(0.0);
            }
        }
        if let Some(v) = parakeet_patch.drop_punct_only {
            out.parakeet_tdt.drop_punct_only = v;
        }
        if let Some(v) = parakeet_patch.encoder_backend {
            out.parakeet_tdt.encoder_backend = v;
        }
    }

    if out.max_new_tokens == 0 {
        return Err(AppError::invalid_input(
            "effective options max_new_tokens must be > 0",
        ));
    }

    Ok(out)
}

pub fn compute_chunk_plan(
    total_samples: usize,
    sample_rate_hz: u32,
    chunk_len_s: f32,
    overlap_s: f32,
) -> AppResult<Vec<(u64, u32)>> {
    if sample_rate_hz == 0 {
        return Err(AppError::invalid_input("sample_rate_hz must be > 0"));
    }
    if !chunk_len_s.is_finite() || chunk_len_s <= 0.0 || !overlap_s.is_finite() || overlap_s < 0.0 {
        return Err(AppError::invalid_input("invalid chunking parameters"));
    }
    if overlap_s >= chunk_len_s {
        return Err(AppError::invalid_input("overlap_s must be < chunk_len_s"));
    }

    let sr = sample_rate_hz as f64;
    let chunk_len_samples = (chunk_len_s as f64 * sr).round().max(1.0) as u64;
    let overlap_samples = (overlap_s as f64 * sr).round().max(0.0) as u64;
    let hop = chunk_len_samples.saturating_sub(overlap_samples).max(1);

    if total_samples == 0 {
        return Ok(vec![(0, chunk_len_samples.min(u32::MAX as u64) as u32)]);
    }

    let total = total_samples as u64;
    let mut plan: Vec<(u64, u32)> = Vec::new();
    let mut start: u64 = 0;
    loop {
        let remaining = total.saturating_sub(start);
        let len = chunk_len_samples.min(remaining.max(1));
        plan.push((start, len.min(u32::MAX as u64) as u32));
        if start.saturating_add(chunk_len_samples) >= total {
            break;
        }
        start = start.saturating_add(hop);
        if start >= total {
            break;
        }
    }
    Ok(plan)
}

pub fn new_run_state(
    wav_meta: TranscriptionRunWavRef,
    chunking: TranscriptionRunChunking,
    base_options: TranscriptionOptions,
    plan: Vec<(u64, u32)>,
) -> TranscriptionRunState {
    let created_unix_ms = now_unix_ms();
    let chunks = plan
        .into_iter()
        .enumerate()
        .map(|(i, (start, len))| ChunkRunState {
            index: i as u32,
            start_sample: start,
            len_samples: len,
            status: ChunkStatus::Pending,
            options_override: TranscriptionOptionsPatch::default(),
            options_used: base_options.clone(),
            result: None,
            error: None,
        })
        .collect();

    TranscriptionRunState {
        schema_version: RUN_STATE_SCHEMA_VERSION,
        created_unix_ms,
        wav: wav_meta,
        chunking,
        base_options,
        chunks,
    }
}

/// The final transcript, once every chunk is done; `None` while any is pending or failed.
pub fn final_text_if_complete(state: &TranscriptionRunState) -> AppResult<Option<String>> {
    if state.chunks.is_empty() || state.chunks.iter().any(|c| c.status != ChunkStatus::Done) {
        return Ok(None);
    }
    build_final_text(state).map(Some)
}

fn build_final_text(state: &TranscriptionRunState) -> AppResult<String> {
    if state.base_options.return_timestamps {
        Ok(merge_timestamped_chunks(state).text)
    } else {
        let mut out = String::new();
        for chunk in &state.chunks {
            let Some(result) = chunk.result.as_ref() else {
                continue;
            };
            let next = result.text.trim();
            if next.is_empty() {
                continue;
            }
            if out.is_empty() {
                out.push_str(next);
                continue;
            }
            let deduped = dedupe_suffix_prefix(&out, next, 240);
            out.push('\n');
            out.push_str(deduped.trim());
        }
        Ok(out)
    }
}

fn dedupe_suffix_prefix(prev: &str, next: &str, max_window: usize) -> String {
    fn clamp_start_to_char_boundary(s: &str, mut idx: usize) -> usize {
        while idx < s.len() && !s.is_char_boundary(idx) {
            idx += 1;
        }
        idx
    }

    fn clamp_end_to_char_boundary(s: &str, mut idx: usize) -> usize {
        while idx > 0 && !s.is_char_boundary(idx) {
            idx -= 1;
        }
        idx
    }

    let prev_start = if prev.len() > max_window {
        clamp_start_to_char_boundary(prev, prev.len().saturating_sub(max_window))
    } else {
        0
    };
    let prev_tail = &prev[prev_start..];

    let next_end = clamp_end_to_char_boundary(next, next.len().min(max_window));
    let next_head = &next[..next_end];

    let mut best = 0usize;
    // Only consider UTF-8 char boundaries for overlap candidates.
    let mut candidates: Vec<usize> = next_head.char_indices().skip(1).map(|(i, _)| i).collect();
    candidates.push(next_head.len());

    for k in candidates {
        if prev_tail.ends_with(&next_head[..k]) {
            best = k;
        }
    }

    next[best..].to_string()
}

fn now_unix_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::domain::{ModelRef, ModelRefPatch, TranscriptionChunkResult};

    fn base_options() -> TranscriptionOptions {
        TranscriptionOptions {
            model: ModelRef {
                repo_id: "istupakov/parakeet-tdt-0.6b-v3-onnx".to_string(),
                revision: Some("main".to_string()),
            },
            language: Some("it".to_string()),
            return_timestamps: false,
            max_new_tokens: 256,
            cpu_threads: 0,
            parakeet_tdt: Default::default(),
        }
    }

    #[test]
    fn dedupe_suffix_prefix_does_not_panic_on_utf8() {
        // Ensure we never slice strings on invalid UTF-8 boundaries.
        let prev = "ciao a tutti, sovranità àèìòù";
        let next = "àèìòù e grazie";
        let out = dedupe_suffix_prefix(prev, next, 10);
        assert!(!out.is_empty());
    }

    #[test]
    fn validate_override_patch_accepts_empty_patch() {
        assert!(validate_override_patch(&TranscriptionOptionsPatch::default()).is_ok());
    }

    #[test]
    fn validate_override_patch_rejects_invalid_values() {
        assert!(
            validate_override_patch(&TranscriptionOptionsPatch {
                max_new_tokens: Some(0),
                ..TranscriptionOptionsPatch::default()
            })
            .is_err()
        );

        assert!(
            validate_override_patch(&TranscriptionOptionsPatch {
                model: Some(ModelRefPatch {
                    repo_id: Some("   ".to_string()),
                    revision: None,
                }),
                ..TranscriptionOptionsPatch::default()
            })
            .is_err()
        );
    }

    #[test]
    fn apply_options_patch_sets_and_clears_fields() {
        let base = base_options();
        let patched = apply_options_patch(
            &base,
            &TranscriptionOptionsPatch {
                model: Some(ModelRefPatch {
                    repo_id: None,
                    revision: Some(None),
                }),
                language: Some(None),
                return_timestamps: Some(true),
                max_new_tokens: Some(128),
                parakeet_tdt: None,
            },
        )
        .unwrap();

        assert_eq!(patched.model.repo_id, base.model.repo_id);
        assert_eq!(patched.model.revision, None);
        assert_eq!(patched.language, None);
        assert!(patched.return_timestamps);
        assert_eq!(patched.max_new_tokens, 128);
    }

    #[test]
    fn compute_chunk_plan_basic() {
        // 16kHz, 30s chunks, 3s overlap => hop = 27s = 432k samples.
        let total_samples = 16_000usize * 60; // 60s
        let plan = compute_chunk_plan(total_samples, 16_000, 30.0, 3.0).unwrap();
        assert!(plan.len() >= 2);
        assert_eq!(plan[0].0, 0);
        assert!(plan[0].1 > 0);
        // Second chunk must start after 0.
        assert!(plan[1].0 > 0);
        // Last chunk must not start beyond total.
        assert!(plan.last().unwrap().0 < total_samples as u64);
    }

    #[test]
    fn final_text_waits_for_every_chunk() {
        let wav = TranscriptionRunWavRef {
            path: "a.wav".to_string(),
            size_bytes: 1,
            modified_unix_ms: 0,
        };
        let chunking = TranscriptionRunChunking {
            sample_rate_hz: 16_000,
            chunk_len_s: 30.0,
            overlap_s: 3.0,
        };
        let mut state = new_run_state(wav, chunking, base_options(), vec![(0, 10), (5, 10)]);
        assert_eq!(final_text_if_complete(&state).unwrap(), None);

        for (chunk, text) in state.chunks.iter_mut().zip(["ciao a tutti", "a tutti voi"]) {
            chunk.status = ChunkStatus::Done;
            chunk.result = Some(TranscriptionChunkResult {
                text: text.to_string(),
                segments: None,
            });
        }
        assert_eq!(
            final_text_if_complete(&state).unwrap().as_deref(),
            Some("ciao a tutti\nvoi")
        );
    }
}
