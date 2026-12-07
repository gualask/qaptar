use crate::shared::kernel::error::{AppError, AppResult};

use super::{
    ChunkRunState, ChunkStatus, TranscriptionOptions, TranscriptionRunChunking,
    TranscriptionRunState, TranscriptionRunWavRef, merge_chunks,
};

/// Checkpoints with another schema version are refused, not migrated.
pub const RUN_STATE_SCHEMA_VERSION: u32 = 2;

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
pub fn final_text_if_complete(state: &TranscriptionRunState) -> Option<String> {
    if state.chunks.is_empty() || state.chunks.iter().any(|c| c.status.awaits_transcription()) {
        return None;
    }
    Some(merge_chunks(state).text)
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
    use crate::transcription::domain::TranscriptionChunkResult;

    fn base_options() -> TranscriptionOptions {
        TranscriptionOptions::default()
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
        assert_eq!(final_text_if_complete(&state), None);

        for (chunk, text) in state
            .chunks
            .iter_mut()
            .zip(["Ciao a tutti.", "A tutti voi"])
        {
            chunk.status = ChunkStatus::Done;
            chunk.result = Some(TranscriptionChunkResult {
                text: text.to_string(),
                segments: None,
            });
        }
        assert_eq!(
            final_text_if_complete(&state).as_deref(),
            Some("Ciao a tutti voi")
        );
    }
}
