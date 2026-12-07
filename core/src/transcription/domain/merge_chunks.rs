//! Joins the chunks of a run into one text. A model that gives word times
//! has overlapping chunks, and each word of an overlap is kept from the
//! chunk where it is farther from the cut; any other model has chunks cut in
//! a pause, whose texts are only put side by side.

use crate::transcription::domain::{ChunkRunState, Transcript, TranscriptionRunState};

/// The languages written without spaces between words, whose chunks are
/// joined without one: Cohere's `NO_SPACE_LANGS`.
const NO_SPACE_LANGUAGES: [&str; 2] = ["ja", "zh"];

/// The run's text so far, from the chunks that have one.
pub fn merge_chunks(state: &TranscriptionRunState) -> Transcript {
    if state.base_options.model.has_word_timestamps() {
        merge_by_time(state)
    } else {
        Transcript {
            text: join_texts(state),
            segments: None,
        }
    }
}

/// Where the two chunks' overlap is halved, in seconds from the WAV's start;
/// `None` when they do not overlap.
fn overlap_midpoint(left: &ChunkRunState, right: &ChunkRunState, rate: f64) -> Option<f64> {
    let end = left.start_sample.saturating_add(left.len_samples.into());
    let overlap = end.checked_sub(right.start_sample)?;
    (overlap > 0).then(|| (right.start_sample as f64 + overlap as f64 / 2.0) / rate)
}

/// Keeps each word whose centre falls on its chunk's side of the midpoints.
fn merge_by_time(state: &TranscriptionRunState) -> Transcript {
    let rate = f64::from(state.sample_rate_hz.max(1));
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

/// The chunks' texts in order, as Cohere's `join_chunk_texts` joins them.
fn join_texts(state: &TranscriptionRunState) -> String {
    let separator = if NO_SPACE_LANGUAGES.contains(&state.base_options.language.as_str()) {
        ""
    } else {
        " "
    };
    state
        .chunks
        .iter()
        .filter_map(|chunk| Some(chunk.result.as_ref()?.text.trim()))
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(separator)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::domain::{
        ChunkStatus, TranscriptionChunkResult, TranscriptionModel, TranscriptionOptions,
        TranscriptionRunWavRef, new_run_state,
    };

    /// A run of `model` whose chunks, 4 samples a second, hold `texts`.
    fn run(
        model: TranscriptionModel,
        plan: Vec<(u64, u32)>,
        texts: &[Option<&str>],
    ) -> TranscriptionRunState {
        let mut state = new_run_state(
            TranscriptionRunWavRef {
                path: "test.wav".into(),
                size_bytes: 0,
                modified_unix_ms: 0,
            },
            4,
            TranscriptionOptions {
                model,
                ..TranscriptionOptions::default()
            },
            plan,
        );
        for (chunk, text) in state.chunks.iter_mut().zip(texts) {
            if let Some(text) = text {
                chunk.status = ChunkStatus::Done;
                chunk.result = Some(TranscriptionChunkResult {
                    text: (*text).into(),
                    segments: None,
                });
            }
        }
        state
    }

    #[test]
    fn texts_are_joined_in_order_without_the_chunks_left_empty() {
        let state = run(
            TranscriptionModel::Cohere,
            vec![(0, 8), (8, 8), (16, 8), (24, 8)],
            &[
                Some(" Va bene. "),
                None,
                Some(""),
                Some("Passiamo al resto."),
            ],
        );
        assert_eq!(merge_chunks(&state).text, "Va bene. Passiamo al resto.");
    }

    #[test]
    fn japanese_and_chinese_are_joined_without_a_space() {
        let mut state = run(
            TranscriptionModel::Cohere,
            vec![(0, 8), (8, 8)],
            &[Some("はい。"), Some("次へ。")],
        );
        state.base_options.language = "ja".into();
        assert_eq!(merge_chunks(&state).text, "はい。次へ。");
    }

    #[test]
    fn a_model_with_word_times_joins_by_them() {
        use crate::transcription::domain::Segment;

        let mut state = run(
            TranscriptionModel::Parakeet,
            vec![(0, 16), (8, 12)],
            &[Some(""), Some("")],
        );
        let words = |words: &[(f32, &str)]| TranscriptionChunkResult {
            text: words
                .iter()
                .map(|(_, text)| *text)
                .collect::<Vec<_>>()
                .join(" "),
            segments: Some(
                words
                    .iter()
                    .map(|&(center, text)| Segment {
                        t0_s: center - 0.125,
                        t1_s: center + 0.125,
                        text: text.into(),
                    })
                    .collect(),
            ),
        };
        state.chunks[0].result = Some(words(&[
            (0.25, "prima"),
            (2.5, "sì"),
            (3.0, "errata"),
            (3.5, "sì"),
        ]));
        state.chunks[1].result = Some(words(&[
            (0.5, "sì"),
            (1.0, "anche"),
            (1.5, "sì"),
            (2.75, "fine"),
        ]));

        let transcript = merge_chunks(&state);

        // Repetitions on each side of the midpoint stay; a tie goes right.
        assert_eq!(transcript.text, "prima sì anche sì fine");
        let segments = transcript.segments.unwrap();
        assert_eq!((segments[2].t0_s, segments[2].t1_s), (2.875, 3.125));
    }
}
