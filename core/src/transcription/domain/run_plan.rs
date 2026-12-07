use super::{
    ChunkRunState, ChunkStatus, TranscriptionModel, TranscriptionOptions, TranscriptionRunState,
    TranscriptionRunWavRef, merge_chunks,
};

/// Checkpoints with another schema version are refused, not migrated.
pub const RUN_STATE_SCHEMA_VERSION: u32 = 3;

/// How a model's audio is cut into chunks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChunkPolicy {
    /// Chunks of `len_s` that overlap by `overlap_s`, for a model whose word
    /// times say which chunk keeps each word of the overlap.
    Overlapping { len_s: f32, overlap_s: f32 },
    /// Chunks of at most `max_s`, without overlap, each cut at the quietest
    /// `window_s` of its last `search_s`, so that the model never hears a
    /// sentence cut short: Cohere drops the unfinished sentence at the end
    /// of a chunk cut mid-word. As Cohere's own long-form transcription does
    /// (`split_audio_chunks_energy` in its `modeling_cohere_asr.py`).
    AtQuietestPoint {
        max_s: f32,
        search_s: f32,
        window_s: f32,
    },
}

impl TranscriptionModel {
    /// How the model's audio is cut into chunks: Cohere's parameters are its
    /// `max_audio_clip_s`, `overlap_chunk_second` and
    /// `min_energy_window_samples` at 16 kHz.
    pub fn chunk_policy(self) -> ChunkPolicy {
        match self {
            Self::Cohere => ChunkPolicy::AtQuietestPoint {
                max_s: 35.0,
                search_s: 5.0,
                window_s: 0.1,
            },
            Self::Parakeet => ChunkPolicy::Overlapping {
                len_s: 30.0,
                overlap_s: 3.0,
            },
        }
    }
}

/// The chunks of `audio`, as start and length in samples: they cover it
/// from end to end, and an empty audio still has one chunk.
pub fn compute_chunk_plan(
    audio: &[f32],
    sample_rate_hz: u32,
    policy: ChunkPolicy,
) -> Vec<(u64, u32)> {
    let samples =
        |seconds: f32| ((f64::from(seconds) * f64::from(sample_rate_hz)).round() as usize).max(1);
    let plan = match policy {
        ChunkPolicy::Overlapping { len_s, overlap_s } => {
            overlapping_plan(audio.len(), samples(len_s), samples(overlap_s))
        }
        ChunkPolicy::AtQuietestPoint {
            max_s,
            search_s,
            window_s,
        } => quietest_point_plan(audio, samples(max_s), samples(search_s), samples(window_s)),
    };
    if plan.is_empty() {
        return vec![(0, 0)];
    }
    plan.into_iter()
        .map(|(start, len)| (start as u64, u32::try_from(len).unwrap_or(u32::MAX)))
        .collect()
}

fn overlapping_plan(total: usize, len: usize, overlap: usize) -> Vec<(usize, usize)> {
    let hop = len.saturating_sub(overlap).max(1);
    let mut plan = Vec::new();
    let mut start = 0;
    while start < total {
        plan.push((start, len.min(total - start)));
        if start + len >= total {
            break;
        }
        start += hop;
    }
    plan
}

fn quietest_point_plan(
    audio: &[f32],
    max: usize,
    search: usize,
    window: usize,
) -> Vec<(usize, usize)> {
    let total = audio.len();
    let mut plan = Vec::new();
    let mut start = 0;
    while start < total {
        if start + max >= total {
            plan.push((start, total - start));
            break;
        }
        let from = start + max - search.min(max);
        let cut = from + quietest_window(&audio[from..start + max], window);
        let cut = cut.clamp(start + 1, total);
        plan.push((start, cut - start));
        start = cut;
    }
    plan
}

/// Where the quietest of `segment`'s whole windows starts, the first of
/// equals; the middle when the segment is no longer than a window.
fn quietest_window(segment: &[f32], window: usize) -> usize {
    if segment.len() <= window {
        return segment.len() / 2;
    }
    let energy = |at: usize| -> f64 {
        segment[at..at + window]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum()
    };
    (0..segment.len() - window)
        .step_by(window)
        .min_by(|&a, &b| energy(a).total_cmp(&energy(b)))
        .unwrap_or(0)
}

pub fn new_run_state(
    wav_meta: TranscriptionRunWavRef,
    sample_rate_hz: u32,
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
        sample_rate_hz,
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

    const RATE: u32 = 16_000;

    fn seconds(s: f32) -> usize {
        (s * RATE as f32) as usize
    }

    /// Speech-like noise, with silence over `gaps` (in seconds).
    fn speech_with_gaps(total_s: f32, gaps: &[(f32, f32)]) -> Vec<f32> {
        (0..seconds(total_s))
            .map(|n| {
                let t = n as f32 / RATE as f32;
                if gaps.iter().any(|&(from, to)| t >= from && t < to) {
                    0.0
                } else {
                    0.3 * ((n * 7919 % 1000) as f32 / 500.0 - 1.0)
                }
            })
            .collect()
    }

    fn assert_covers(plan: &[(u64, u32)], total: usize) {
        let mut end = 0;
        for &(start, len) in plan {
            assert_eq!(start, end, "{plan:?}");
            end = start + u64::from(len);
        }
        assert_eq!(end, total as u64, "{plan:?}");
    }

    #[test]
    fn overlapping_chunks_step_by_the_length_less_the_overlap() {
        let audio = vec![0.0; seconds(60.0)];
        let plan = compute_chunk_plan(&audio, RATE, TranscriptionModel::Parakeet.chunk_policy());
        let starts: Vec<u64> = plan.iter().map(|&(start, _)| start).collect();
        assert_eq!(starts, [0, 27 * 16_000, 54 * 16_000]);
        assert_eq!(plan[0].1, 30 * 16_000);
        assert_eq!(plan[2].1, 6 * 16_000, "the last chunk ends with the audio");
    }

    #[test]
    fn up_to_35_seconds_cohere_hears_the_audio_whole() {
        let audio = speech_with_gaps(35.0, &[]);
        let plan = compute_chunk_plan(&audio, RATE, TranscriptionModel::Cohere.chunk_policy());
        assert_eq!(plan, [(0, seconds(35.0) as u32)]);
    }

    /// A pause in the last 5 s of each 35 s is where the chunk ends; one
    /// earlier is not, even if longer.
    #[test]
    fn cohere_chunks_end_in_the_pause_before_35_seconds() {
        let audio = speech_with_gaps(80.0, &[(10.0, 13.0), (31.0, 31.5), (62.0, 62.4)]);
        let plan = compute_chunk_plan(&audio, RATE, TranscriptionModel::Cohere.chunk_policy());

        assert_covers(&plan, audio.len());
        let cuts: Vec<f32> = plan[1..]
            .iter()
            .map(|&(start, _)| start as f32 / RATE as f32)
            .collect();
        assert_eq!(cuts.len(), 2, "{cuts:?}");
        assert!((31.0..31.5).contains(&cuts[0]), "{cuts:?}");
        assert!((62.0..62.4).contains(&cuts[1]), "{cuts:?}");
        assert!(plan.iter().all(|&(_, len)| len as usize <= seconds(35.0)));
    }

    #[test]
    fn without_a_pause_a_cohere_chunk_still_ends_within_35_seconds() {
        let audio = speech_with_gaps(100.0, &[]);
        let plan = compute_chunk_plan(&audio, RATE, TranscriptionModel::Cohere.chunk_policy());
        assert_covers(&plan, audio.len());
        assert!(plan.iter().all(|&(_, len)| len as usize <= seconds(35.0)));
        assert!(
            plan[..plan.len() - 1]
                .iter()
                .all(|&(_, len)| len as usize >= seconds(30.0))
        );
    }

    #[test]
    fn empty_audio_has_one_empty_chunk() {
        for model in [TranscriptionModel::Cohere, TranscriptionModel::Parakeet] {
            assert_eq!(
                compute_chunk_plan(&[], RATE, model.chunk_policy()),
                [(0, 0)]
            );
        }
    }

    #[test]
    fn final_text_waits_for_every_chunk() {
        let wav = TranscriptionRunWavRef {
            path: "a.wav".to_string(),
            size_bytes: 1,
            modified_unix_ms: 0,
        };
        let mut state = new_run_state(wav, RATE, base_options(), vec![(0, 10), (10, 10)]);
        assert_eq!(final_text_if_complete(&state), None);

        for (chunk, text) in state.chunks.iter_mut().zip(["Ciao a tutti.", "Iniziamo."]) {
            chunk.status = ChunkStatus::Done;
            chunk.result = Some(TranscriptionChunkResult {
                text: text.to_string(),
                segments: None,
            });
        }
        assert_eq!(
            final_text_if_complete(&state).as_deref(),
            Some("Ciao a tutti. Iniziamo.")
        );
    }
}
