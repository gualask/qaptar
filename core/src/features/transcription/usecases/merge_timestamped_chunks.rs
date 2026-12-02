use crate::features::transcription::domain::{ChunkRunState, Transcript, TranscriptionRunState};

fn overlap_midpoint(left: &ChunkRunState, right: &ChunkRunState, rate: f64) -> Option<f64> {
    let end = left.start_sample.saturating_add(left.len_samples.into());
    let overlap = end.checked_sub(right.start_sample)?;
    (overlap > 0).then(|| (right.start_sample as f64 + overlap as f64 / 2.0) / rate)
}

pub(in crate::features::transcription) fn merge_timestamped_chunks(
    state: &TranscriptionRunState,
) -> Transcript {
    let rate = f64::from(state.chunking.sample_rate_hz.max(1));
    let mut chunks = state
        .chunks
        .iter()
        .filter_map(|chunk| {
            let words = chunk.result.as_ref()?.segments.as_deref()?;
            (!words.is_empty()).then_some((chunk, words))
        })
        .peekable();
    let mut lower = None;
    let mut segments = Vec::new();
    while let Some((chunk, words)) = chunks.next() {
        let upper = chunks
            .peek()
            .and_then(|(next, _)| overlap_midpoint(chunk, next, rate));
        let offset = chunk.start_sample as f64 / rate;
        for word in words {
            let center = offset + (f64::from(word.t0_s) + f64::from(word.t1_s)) / 2.0;
            if lower.is_some_and(|cut| center < cut) || upper.is_some_and(|cut| center >= cut) {
                continue;
            }
            let mut absolute = word.clone();
            absolute.t0_s = (offset + f64::from(word.t0_s)) as f32;
            absolute.t1_s = (offset + f64::from(word.t1_s)) as f32;
            segments.push(absolute);
        }
        lower = upper;
    }

    let text = segments
        .iter()
        .map(|word| word.text.trim())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    Transcript {
        text,
        segments: Some(segments),
    }
}
