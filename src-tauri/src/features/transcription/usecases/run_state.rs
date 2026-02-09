use std::path::{Path, PathBuf};

use crate::features::transcription::domain::{
    ChunkRunState, ChunkStatus, TranscriptionRunChunking, TranscriptionRunState,
    TranscriptionRunWavRef,
};
use crate::shared::error::{AppError, AppResult};

const SCHEMA_VERSION: u32 = 1;

pub fn validate_override_patch(patch: &serde_json::Value) -> AppResult<()> {
    if patch.is_null() {
        return Ok(());
    }
    if !patch.is_object() {
        return Err(AppError::invalid_input(
            "override patch must be a JSON object (or null)",
        ));
    }
    Ok(())
}

pub fn merge_options_json(base: &serde_json::Value, patch: &serde_json::Value) -> serde_json::Value {
    // RFC 7386-ish merge: object keys merge recursively, other types replace.
    if patch.is_null() {
        return base.clone();
    }
    match (base, patch) {
        (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
            let mut out = serde_json::Map::new();
            for (k, v) in a {
                out.insert(k.clone(), v.clone());
            }
            for (k, v_patch) in b {
                if v_patch.is_null() {
                    out.remove(k);
                    continue;
                }
                let v_base = out.get(k).cloned().unwrap_or(serde_json::Value::Null);
                out.insert(k.clone(), merge_options_json(&v_base, v_patch));
            }
            serde_json::Value::Object(out)
        }
        (_, other) => other.clone(),
    }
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
    if !chunk_len_s.is_finite() || chunk_len_s <= 0.0 || !overlap_s.is_finite() || overlap_s < 0.0
    {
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
    wav_path: &Path,
    wav_meta: TranscriptionRunWavRef,
    chunking: TranscriptionRunChunking,
    base_options: serde_json::Value,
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
            options_override: serde_json::Value::Object(serde_json::Map::new()),
            options_used: serde_json::Value::Object(serde_json::Map::new()),
            result: None,
            error: None,
        })
        .collect();

    let _ = wav_path; // keep signature intentional; wav info is already in wav_meta.
    TranscriptionRunState {
        schema_version: SCHEMA_VERSION,
        created_unix_ms,
        wav: wav_meta,
        chunking,
        base_options,
        chunks,
    }
}

pub fn load_run_state(path: &Path) -> AppResult<TranscriptionRunState> {
    let s = std::fs::read_to_string(path).map_err(|e| AppError::io_path("read run state", path, e))?;
    let state: TranscriptionRunState =
        serde_json::from_str(&s).map_err(|e| AppError::invalid_input(format!("invalid run state json: {e}")))?;
    if state.schema_version != SCHEMA_VERSION {
        return Err(AppError::invalid_input(format!(
            "unsupported run state schema version: {}",
            state.schema_version
        )));
    }
    Ok(state)
}

pub fn save_run_state_atomic(path: &Path, state: &TranscriptionRunState) -> AppResult<()> {
    let dir = path.parent().ok_or_else(|| AppError::invalid_input("invalid run_state_path"))?;
    std::fs::create_dir_all(dir).map_err(|e| AppError::io_path("create run state dir", dir, e))?;

    let tmp = tmp_sibling_path(path);
    let bak = bak_sibling_path(path);
    let data = serde_json::to_vec_pretty(state)
        .map_err(|e| AppError::invalid_input(format!("serialize run state failed: {e}")))?;
    std::fs::write(&tmp, data).map_err(|e| AppError::io_path("write run state tmp", &tmp, e))?;

    if path.exists() {
        let _ = std::fs::remove_file(&bak);
        let _ = std::fs::rename(path, &bak);
    }

    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::rename(&bak, path);
        return Err(AppError::io_path("rename run state", path, e));
    }
    let _ = std::fs::remove_file(&bak);
    Ok(())
}

pub fn generate_final_txt_if_complete(
    run_state_path: &Path,
    state: &TranscriptionRunState,
    final_txt_path: &Path,
) -> AppResult<()> {
    if state.chunks.is_empty() {
        return Ok(());
    }
    if state.chunks.iter().any(|c| c.status != ChunkStatus::Done) {
        return Ok(());
    }

    let content = build_final_text(state)?;
    std::fs::create_dir_all(final_txt_path.parent().unwrap_or_else(|| Path::new(".")))
        .map_err(|e| AppError::io_path("create final dir", final_txt_path, e))?;
    let tmp = tmp_sibling_path(final_txt_path);
    let bak = bak_sibling_path(final_txt_path);
    std::fs::write(&tmp, content).map_err(|e| AppError::io_path("write final txt tmp", &tmp, e))?;

    if final_txt_path.exists() {
        let _ = std::fs::remove_file(&bak);
        let _ = std::fs::rename(final_txt_path, &bak);
    }
    if let Err(e) = std::fs::rename(&tmp, final_txt_path) {
        let _ = std::fs::rename(&bak, final_txt_path);
        return Err(AppError::io_path("rename final txt", final_txt_path, e));
    }
    let _ = std::fs::remove_file(&bak);

    // Touch run state after final generation for easier debugging (optional).
    let _ = run_state_path;
    Ok(())
}

fn build_final_text(state: &TranscriptionRunState) -> AppResult<String> {
    // Determine if timestamps are enabled from base_options.
    let return_timestamps = state
        .base_options
        .get("return_timestamps")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if return_timestamps {
        // Merge segments across chunks using the same overlap cutoff policy used at runtime.
        let sr = state.chunking.sample_rate_hz.max(1) as f32;
        let overlap_s = state.chunking.overlap_s.max(0.0);
        let cutoff_delta_s = overlap_s / 2.0;

        let mut all: Vec<crate::features::transcription::domain::Segment> = Vec::new();
        let mut last_end_s: f32 = 0.0;

        for chunk in &state.chunks {
            let Some(result) = chunk.result.as_ref() else {
                continue;
            };
            let Some(segs) = result.segments.as_ref() else {
                continue;
            };

            let chunk_offset_s = chunk.start_sample as f32 / sr;
            let cutoff_s = (last_end_s - cutoff_delta_s).max(0.0);

            for mut s in segs.clone() {
                s.t0_s += chunk_offset_s;
                s.t1_s += chunk_offset_s;
                if s.t1_s <= cutoff_s {
                    continue;
                }
                last_end_s = last_end_s.max(s.t1_s);
                all.push(s);
            }
        }

        Ok(all
            .iter()
            .map(|s| s.text.trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" "))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupe_suffix_prefix_does_not_panic_on_utf8() {
        // Ensure we never slice strings on invalid UTF-8 boundaries.
        let prev = "ciao a tutti, sovranità àèìòù";
        let next = "àèìòù e grazie";
        let out = dedupe_suffix_prefix(prev, next, 10);
        assert!(!out.is_empty());
    }

    #[test]
    fn validate_override_patch_accepts_null_or_object() {
        assert!(validate_override_patch(&serde_json::Value::Null).is_ok());
        assert!(validate_override_patch(&serde_json::json!({})).is_ok());
        assert!(validate_override_patch(&serde_json::json!({"a": 1})).is_ok());

        assert!(validate_override_patch(&serde_json::json!(true)).is_err());
        assert!(validate_override_patch(&serde_json::json!(123)).is_err());
        assert!(validate_override_patch(&serde_json::json!("x")).is_err());
        assert!(validate_override_patch(&serde_json::json!([])).is_err());
    }

    #[test]
    fn merge_options_json_is_rfc_7386_ish() {
        let base = serde_json::json!({
            "a": 1,
            "b": { "x": 1, "y": 2 },
            "c": [1, 2],
        });
        let patch = serde_json::json!({
            "b": { "y": null, "z": 3 },
            "c": [9],
            "d": true,
        });
        let out = merge_options_json(&base, &patch);
        assert_eq!(
            out,
            serde_json::json!({
                "a": 1,
                "b": { "x": 1, "z": 3 },
                "c": [9],
                "d": true,
            })
        );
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
    fn save_and_load_run_state_roundtrip() {
        let dir = std::env::temp_dir().join("qaptar-run-state-tests");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("roundtrip.json");

        let wav = TranscriptionRunWavRef {
            path: "C:\\test.wav".to_string(),
            size_bytes: 123,
            modified_unix_ms: 456,
        };
        let chunking = TranscriptionRunChunking {
            sample_rate_hz: 16_000,
            chunk_len_s: 30.0,
            overlap_s: 3.0,
        };
        let state = new_run_state(
            Path::new("C:\\test.wav"),
            wav,
            chunking,
            serde_json::json!({"return_timestamps": false}),
            vec![(0, 1600), (1000, 1600)],
        );

        save_run_state_atomic(&path, &state).unwrap();
        let loaded = load_run_state(&path).unwrap();

        assert_eq!(loaded.schema_version, state.schema_version);
        assert_eq!(loaded.wav.size_bytes, 123);
        assert_eq!(loaded.chunking.sample_rate_hz, 16_000);
        assert_eq!(loaded.chunks.len(), 2);
        assert_eq!(loaded.chunks[0].status, ChunkStatus::Pending);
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

fn tmp_sibling_path(path: &Path) -> PathBuf {
    let mut tmp = path.to_path_buf();
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("state.json");
    tmp.set_file_name(format!("{name}.tmp"));
    tmp
}

fn bak_sibling_path(path: &Path) -> PathBuf {
    let mut bak = path.to_path_buf();
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("state.json");
    bak.set_file_name(format!("{name}.bak"));
    bak
}

fn now_unix_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
