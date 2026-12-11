use super::{
    ChunkRunState, ChunkStatus, TranscriptionOptions, TranscriptionRunState,
    TranscriptionRunWavRef, merge_chunks,
};
use crate::shared::kernel::clock::now_ms;

/// Checkpoints with another schema version are refused, not migrated.
pub const RUN_STATE_SCHEMA_VERSION: u32 = 5;

/// The longest chunk: Cohere's `max_audio_clip_s`.
const MAX_CHUNK_S: f32 = 35.0;
/// How much of a chunk's end is searched for the cut: Cohere's
/// `overlap_chunk_second`.
const CUT_SEARCH_S: f32 = 5.0;
/// The window whose energy is measured, as in Cohere's energy split.
const CUT_WINDOW_S: f32 = 0.1;

/// The chunks of `audio`, as start and length in samples: they cover it
/// from end to end, and an empty audio still has one chunk. A chunk lasts
/// at most `MAX_CHUNK_S` and is cut, without overlap, at the quietest
/// `CUT_WINDOW_S` of its last `CUT_SEARCH_S`, so that the model never hears
/// a word cut short: Cohere gets the words around a cut inside a word
/// wrong. As Cohere's own long-form transcription does
/// (`_split_audio_chunks_energy` in its reference processor).
pub fn compute_chunk_plan(audio: &[f32], sample_rate_hz: u32) -> Vec<(u64, u32)> {
    let plan = quietest_point_plan(
        audio,
        samples(MAX_CHUNK_S, sample_rate_hz),
        samples(CUT_SEARCH_S, sample_rate_hz),
        samples(CUT_WINDOW_S, sample_rate_hz),
    );
    if plan.is_empty() {
        return vec![(0, 0)];
    }
    plan.into_iter()
        .map(|(start, len)| (start as u64, u32::try_from(len).unwrap_or(u32::MAX)))
        .collect()
}

/// Where a chunk the engine could not transcribe whole is cut in two: at the
/// quietest `CUT_WINDOW_S` of the `CUT_SEARCH_S` around its middle, in a
/// pause like the plan's own cuts.
pub fn halving_point(chunk: &[f32], sample_rate_hz: u32) -> usize {
    let search = samples(CUT_SEARCH_S, sample_rate_hz).min(chunk.len());
    let from = (chunk.len() - search) / 2;
    from + quietest_window(
        &chunk[from..from + search],
        samples(CUT_WINDOW_S, sample_rate_hz),
    )
}

fn samples(seconds: f32, sample_rate_hz: u32) -> usize {
    ((f64::from(seconds) * f64::from(sample_rate_hz)).round() as usize).max(1)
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
    let created_unix_ms = now_ms();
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
        speakers: None,
    }
}

/// The final transcript, once the run is done; `None` before.
pub fn final_text_if_complete(state: &TranscriptionRunState) -> Option<String> {
    state.is_finished().then(|| merge_chunks(state).text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::domain::{RunStep, Speakers, Transcript};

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
    fn up_to_35_seconds_the_audio_is_one_chunk() {
        let audio = speech_with_gaps(35.0, &[]);
        let plan = compute_chunk_plan(&audio, RATE);
        assert_eq!(plan, [(0, seconds(35.0) as u32)]);
    }

    /// A pause in the last 5 s of each 35 s is where the chunk ends; one
    /// earlier is not, even if longer.
    #[test]
    fn chunks_end_in_the_pause_before_35_seconds() {
        let audio = speech_with_gaps(80.0, &[(10.0, 13.0), (31.0, 31.5), (62.0, 62.4)]);
        let plan = compute_chunk_plan(&audio, RATE);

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
    fn without_a_pause_a_chunk_still_ends_within_35_seconds() {
        let audio = speech_with_gaps(100.0, &[]);
        let plan = compute_chunk_plan(&audio, RATE);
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
        assert_eq!(compute_chunk_plan(&[], RATE), [(0, 0)]);
    }

    /// A pause in the 5 s around the middle is where a chunk is cut in
    /// two; one outside them is not, even if longer.
    #[test]
    fn a_chunk_is_halved_in_the_pause_around_its_middle() {
        let chunk = speech_with_gaps(34.0, &[(5.0, 9.0), (18.2, 18.6)]);

        let cut = halving_point(&chunk, RATE) as f32 / RATE as f32;

        assert!((18.2..18.6).contains(&cut), "{cut}");
    }

    #[test]
    fn without_a_pause_a_chunk_is_still_halved_around_its_middle() {
        let chunk = speech_with_gaps(34.0, &[]);

        let cut = halving_point(&chunk, RATE) as f32 / RATE as f32;

        assert!((14.5..19.5).contains(&cut), "{cut}");
    }

    #[test]
    fn a_chunk_shorter_than_the_search_is_halved_inside_itself() {
        let chunk = speech_with_gaps(2.0, &[(0.9, 1.1)]);

        let cut = halving_point(&chunk, RATE) as f32 / RATE as f32;

        assert!((0.9..1.1).contains(&cut), "{cut}");
        assert_eq!(halving_point(&[], RATE), 0);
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
            chunk.result = Some(Transcript::from(text).into());
        }
        assert_eq!(
            final_text_if_complete(&state).as_deref(),
            Some("Ciao a tutti. Iniziamo.")
        );
    }

    /// A run with `speaker_lines` ends once it has looked for its speakers,
    /// whatever it found: a diarizer that failed leaves one paragraph.
    #[test]
    fn with_speaker_lines_the_final_text_also_waits_for_the_speakers() {
        let wav = TranscriptionRunWavRef {
            path: "a.wav".to_string(),
            size_bytes: 1,
            modified_unix_ms: 0,
        };
        let options = TranscriptionOptions {
            speaker_lines: true,
            ..base_options()
        };
        let mut state = new_run_state(wav, RATE, options, vec![(0, 10)]);
        state.chunks[0].status = ChunkStatus::Done;
        state.chunks[0].result = Some(Transcript::from("Ciao a tutti.").into());

        assert_eq!(state.next_step(), Some(RunStep::Speakers));
        assert_eq!(final_text_if_complete(&state), None);

        state.speakers = Some(Speakers::Failed("out of memory".into()));
        assert_eq!(state.next_step(), None);
        assert_eq!(
            final_text_if_complete(&state).as_deref(),
            Some("Ciao a tutti.")
        );
    }
}
