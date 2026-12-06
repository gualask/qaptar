//! Joins the chunks of a run into one text. Adjacent chunks share an
//! overlap, so each one transcribes its stretch twice: the join keeps the
//! first half of the overlap from the earlier chunk and the second half from
//! the later one, where each is far from its chunk's cut edge.

use crate::transcription::domain::{ChunkRunState, Transcript, TranscriptionRunState};

/// The fewest words that must agree before two chunks' texts count as
/// overlapping: a single word in common is often chance.
const MIN_MATCHING_WORDS: usize = 2;

/// The share of aligned words that must agree, as numerator and
/// denominator: the two transcriptions of the overlap seldom agree on every
/// word, least of all at the chunk's edges.
const MIN_MATCHING_SHARE: (usize, usize) = (3, 5);

/// The run's text so far, from the chunks that have one. A model that gives
/// word times joins by them, any other by the words' text.
pub fn merge_chunks(state: &TranscriptionRunState) -> Transcript {
    if state.base_options.model.has_word_timestamps() {
        merge_by_time(state)
    } else {
        Transcript {
            text: merge_by_text(state),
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

/// Finds the overlap as the longest run of the earlier chunk's last words
/// that, aligned word by word, agrees with the later chunk's first words,
/// then halves it, as the `transformers` speech pipeline does with tokens.
fn merge_by_text(state: &TranscriptionRunState) -> String {
    let rate = f64::from(state.chunking.sample_rate_hz.max(1));
    let mut merged: Vec<&str> = Vec::new();
    // The words at the end of `merged` that came from the previous chunk,
    // while it is the one next to the current chunk and overlaps it.
    let mut previous_words = 0;
    let mut previous: Option<&ChunkRunState> = None;
    for chunk in &state.chunks {
        let words: Vec<&str> = chunk
            .result
            .as_ref()
            .map(|result| result.text.split_whitespace().collect())
            .unwrap_or_default();
        let overlaps = previous.is_some_and(|left| overlap_midpoint(left, chunk, rate).is_some());
        let overlap = if overlaps {
            overlap_words(&merged[merged.len() - previous_words..], &words)
        } else {
            0
        };
        let from_later = overlap / 2;
        merged.truncate(merged.len() - (overlap - from_later));
        merged.extend(&words[from_later..]);
        previous_words = words.len() - from_later;
        previous = (!words.is_empty()).then_some(chunk);
    }
    merged.join(" ")
}

/// How many words the earlier chunk's `tail` and the later chunk's `head`
/// share: the length whose word-by-word alignment agrees on the most words,
/// or 0 when none agrees enough.
fn overlap_words(tail: &[&str], head: &[&str]) -> usize {
    let tail: Vec<String> = tail.iter().map(|word| comparable(word)).collect();
    let head: Vec<String> = head.iter().map(|word| comparable(word)).collect();
    let (numerator, denominator) = MIN_MATCHING_SHARE;
    let mut best = (0, 0);
    for len in 1..=tail.len().min(head.len()) {
        let matching = tail[tail.len() - len..]
            .iter()
            .zip(&head[..len])
            .filter(|(left, right)| !left.is_empty() && left == right)
            .count();
        if matching >= MIN_MATCHING_WORDS
            && matching * denominator >= len * numerator
            && matching > best.0
        {
            best = (matching, len);
        }
    }
    best.1
}

/// A word without the case and punctuation that differ between two
/// transcriptions of the same speech: a chunk starts with a capital and
/// ends with a full stop where the other chunk goes on.
fn comparable(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::domain::{
        ChunkStatus, TranscriptionChunkResult, TranscriptionModel, TranscriptionOptions,
        TranscriptionRunChunking, TranscriptionRunWavRef, new_run_state,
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
            TranscriptionRunChunking {
                sample_rate_hz: 4,
                chunk_len_s: 4.0,
                overlap_s: 2.0,
            },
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

    fn text_of(plan: Vec<(u64, u32)>, texts: &[Option<&str>]) -> String {
        merge_chunks(&run(TranscriptionModel::Cohere, plan, texts)).text
    }

    const OVERLAPPING: [(u64, u32); 2] = [(0, 16), (8, 16)];

    #[test]
    fn the_overlap_is_written_once_whatever_its_case_and_punctuation() {
        // Two chunks of a real meeting, as Cohere wrote them.
        let text = text_of(
            OVERLAPPING.to_vec(),
            &[
                Some("e poi tu con quella mail ti interfacci con l'ufficio."),
                Some("Tu con quella mail ti interfacci con l'ufficio acquisti e"),
            ],
        );

        assert_eq!(
            text,
            "e poi tu con quella mail ti interfacci con l'ufficio acquisti e"
        );
    }

    #[test]
    fn a_word_heard_differently_in_the_overlap_does_not_hide_it() {
        let text = text_of(
            OVERLAPPING.to_vec(),
            &[
                Some("domani alle dieci la riunione col fornitore"),
                Some("Riunione con fornitore, poi il resto."),
            ],
        );

        assert_eq!(
            text,
            "domani alle dieci la riunione con fornitore, poi il resto."
        );
    }

    #[test]
    fn a_single_word_in_common_is_kept_twice() {
        let text = text_of(
            OVERLAPPING.to_vec(),
            &[
                Some("Allora siamo d'accordo, sì."),
                Some("Sì. Passiamo al resto."),
            ],
        );

        assert_eq!(text, "Allora siamo d'accordo, sì. Sì. Passiamo al resto.");
    }

    #[test]
    fn chunks_that_do_not_overlap_or_are_not_adjacent_are_only_joined() {
        let apart = text_of(
            vec![(0, 8), (8, 8)],
            &[Some("va bene va bene"), Some("va bene va bene")],
        );
        assert_eq!(apart, "va bene va bene va bene va bene");

        let gap = text_of(
            vec![(0, 16), (8, 16), (16, 16)],
            &[Some("va bene va bene"), None, Some("va bene va bene")],
        );
        assert_eq!(gap, "va bene va bene va bene va bene");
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
