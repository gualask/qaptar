use std::path::{Path, PathBuf};

use crate::features::transcription::domain::{
    ChunkRunState, ChunkStatus, TranscriptionOptions, TranscriptionOptionsPatch,
    TranscriptionRunChunking, TranscriptionRunState, TranscriptionRunWavRef,
};
use crate::shared::error::{AppError, AppResult};

const SCHEMA_VERSION: u32 = 1;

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
        schema_version: SCHEMA_VERSION,
        created_unix_ms,
        wav: wav_meta,
        chunking,
        base_options,
        chunks,
    }
}

pub fn load_run_state(path: &Path) -> AppResult<TranscriptionRunState> {
    if !path.exists() {
        try_recover_from_bak(path);
    }
    let s =
        std::fs::read_to_string(path).map_err(|e| AppError::io_path("read run state", path, e))?;
    let state: TranscriptionRunState = serde_json::from_str(&s)
        .map_err(|e| AppError::invalid_input(format!("invalid run state json: {e}")))?;
    if state.schema_version != SCHEMA_VERSION {
        return Err(AppError::invalid_input(format!(
            "unsupported run state schema version: {}",
            state.schema_version
        )));
    }
    Ok(state)
}

pub fn save_run_state_atomic(path: &Path, state: &TranscriptionRunState) -> AppResult<()> {
    let dir = path
        .parent()
        .ok_or_else(|| AppError::invalid_input("invalid run_state_path"))?;
    std::fs::create_dir_all(dir).map_err(|e| AppError::io_path("create run state dir", dir, e))?;

    let data = serde_json::to_vec_pretty(state)
        .map_err(|e| AppError::invalid_input(format!("serialize run state failed: {e}")))?;
    write_atomic(path, &data, "write run state tmp", "rename run state")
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
    write_atomic(
        final_txt_path,
        content.as_bytes(),
        "write final txt tmp",
        "rename final txt",
    )?;

    // Touch run state after final generation for easier debugging (optional).
    let _ = run_state_path;
    Ok(())
}

fn build_final_text(state: &TranscriptionRunState) -> AppResult<String> {
    // Determine if timestamps are enabled from base_options.
    let return_timestamps = state.base_options.return_timestamps;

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

fn write_atomic(
    path: &Path,
    data: &[u8],
    write_tmp_op: &'static str,
    rename_op: &'static str,
) -> AppResult<()> {
    let tmp = tmp_sibling_path(path);
    let bak = bak_sibling_path(path);
    std::fs::write(&tmp, data).map_err(|e| AppError::io_path(write_tmp_op, &tmp, e))?;

    if path.exists() {
        let _ = std::fs::remove_file(&bak);
        let _ = std::fs::rename(path, &bak);
    }

    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::rename(&bak, path);
        return Err(AppError::io_path(rename_op, path, e));
    }
    let _ = std::fs::remove_file(&bak);
    Ok(())
}

/// If `path` is missing but its `.bak` sibling exists from an interrupted
/// `write_atomic`, restore it by renaming `.bak` back to `path`.
fn try_recover_from_bak(path: &Path) {
    let bak = bak_sibling_path(path);
    if bak.exists() && !path.exists() {
        let _ = std::fs::rename(&bak, path);
    }
}

/// Sweep a directory restoring orphan `*.json.bak` files left by interrupted
/// atomic writes (i.e. the `.json` sibling does not exist).
pub fn recover_orphan_bak_files_in_dir(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let bak_path = entry.path();
        let Some(name) = bak_path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(stripped) = name.strip_suffix(".bak") else {
            continue;
        };
        if !stripped.ends_with(".json") {
            continue;
        }
        let mut target = bak_path.clone();
        target.set_file_name(stripped);
        if !target.exists() {
            let _ = std::fs::rename(&bak_path, &target);
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::transcription::domain::{ModelRef, ModelRefPatch};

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
        assert!(validate_override_patch(&TranscriptionOptionsPatch {
            max_new_tokens: Some(0),
            ..TranscriptionOptionsPatch::default()
        })
        .is_err());

        assert!(validate_override_patch(&TranscriptionOptionsPatch {
            model: Some(ModelRefPatch {
                repo_id: Some("   ".to_string()),
                revision: None,
            }),
            ..TranscriptionOptionsPatch::default()
        })
        .is_err());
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
        let state = new_run_state(wav, chunking, base_options(), vec![(0, 1600), (1000, 1600)]);

        save_run_state_atomic(&path, &state).unwrap();
        let loaded = load_run_state(&path).unwrap();

        assert_eq!(loaded.schema_version, state.schema_version);
        assert_eq!(loaded.wav.size_bytes, 123);
        assert_eq!(loaded.chunking.sample_rate_hz, 16_000);
        assert_eq!(loaded.chunks.len(), 2);
        assert_eq!(loaded.chunks[0].status, ChunkStatus::Pending);
        assert_eq!(
            loaded.base_options.model.repo_id,
            "istupakov/parakeet-tdt-0.6b-v3-onnx"
        );
        assert_eq!(loaded.chunks[0].options_used, loaded.base_options);
    }
}
