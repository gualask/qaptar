//! Joins the chunks of a run into one text: the chunks are cut in a pause
//! and do not overlap, so their texts are only put side by side. A run with
//! `speaker_lines` whose speakers were found starts a line wherever the
//! speaker changes.

use crate::transcription::domain::{
    LineWord, Speakers, Transcript, TranscriptionChunkResult, TranscriptionRunState, ms_at_sample,
    speaker_lines,
};

/// The languages written without spaces between words, whose chunks are
/// joined without one, as Cohere's long-form transcription joins them.
const NO_SPACE_LANGUAGES: [&str; 2] = ["ja", "zh"];

/// The run's text so far: the texts of the chunks that have one, in order,
/// joined by `join_texts`, or in lines by speaker once the run has its
/// speaker turns.
pub fn merge_chunks(state: &TranscriptionRunState) -> Transcript {
    let language = &state.base_options.language;
    let text = match &state.speakers {
        Some(Speakers::Found(turns)) if state.base_options.speaker_lines => {
            speaker_lines(&line_words(state), turns, separator(language))
        }
        _ => join_texts(
            language,
            state
                .chunks
                .iter()
                .filter_map(|chunk| Some(chunk.result.as_ref()?.text.as_str())),
        ),
    };
    Transcript::from(text)
}

/// The texts that say something, in order, joined as Cohere's long-form
/// transcription joins them in `language`.
pub fn join_texts<'a>(language: &str, texts: impl IntoIterator<Item = &'a str>) -> String {
    texts
        .into_iter()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(separator(language))
}

fn separator(language: &str) -> &'static str {
    if NO_SPACE_LANGUAGES.contains(&language) {
        ""
    } else {
        " "
    }
}

/// Every chunk's words, timed from the start of the recording; the text of
/// a chunk the model could not time, as one untimed word.
fn line_words(state: &TranscriptionRunState) -> Vec<LineWord<'_>> {
    state
        .chunks
        .iter()
        .filter_map(|chunk| {
            let offset_ms = ms_at_sample(chunk.start_sample, state.sample_rate_hz);
            Some(chunk_words(chunk.result.as_ref()?, offset_ms))
        })
        .flatten()
        .collect()
}

/// A chunk's words, timed from the start of the recording, the chunk
/// starting `offset_ms` into it; its text as one untimed word when the
/// model could not time it.
fn chunk_words(result: &TranscriptionChunkResult, offset_ms: u32) -> Vec<LineWord<'_>> {
    if result.words.is_empty() {
        let text = result.text.trim();
        return (!text.is_empty())
            .then_some(LineWord {
                text,
                span_ms: None,
            })
            .into_iter()
            .collect();
    }
    result
        .words
        .iter()
        .map(|word| LineWord {
            text: word.text.as_str(),
            span_ms: Some(word.span_later_by(offset_ms)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::domain::{
        ChunkStatus, SpeakerTurn, Speakers, TimedWord, TranscriptionChunkResult,
        TranscriptionOptions, TranscriptionRunWavRef, new_run_state,
    };

    /// A run whose chunks, 4 samples a second, hold `texts`.
    fn run(plan: Vec<(u64, u32)>, texts: &[Option<&str>]) -> TranscriptionRunState {
        let mut state = new_run_state(
            TranscriptionRunWavRef {
                path: "test.wav".into(),
                size_bytes: 0,
                modified_unix_ms: 0,
            },
            4,
            TranscriptionOptions::default(),
            plan,
        );
        for (chunk, text) in state.chunks.iter_mut().zip(texts) {
            if let Some(text) = text {
                chunk.status = ChunkStatus::Done;
                chunk.result = Some(Transcript::from(*text).into());
            }
        }
        state
    }

    #[test]
    fn texts_are_joined_in_order_without_the_chunks_left_empty() {
        let state = run(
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
        let mut state = run(vec![(0, 8), (8, 8)], &[Some("はい。"), Some("次へ。")]);
        state.base_options.language = "ja".into();
        assert_eq!(merge_chunks(&state).text, "はい。次へ。");
    }

    /// Two chunks of 10 s at 4 samples a second, the first timed word by
    /// word, the second as the model gave it.
    fn run_with_speakers(speakers: Option<Speakers>) -> TranscriptionRunState {
        let mut state = run(vec![(0, 40), (40, 40)], &[None, None]);
        state.base_options.speaker_lines = true;
        state.speakers = speakers;
        let word = |start_ms, end_ms, text: &str| TimedWord {
            start_ms,
            end_ms,
            text: text.into(),
        };
        let results = [
            TranscriptionChunkResult {
                text: "Ci sei? Sì.".into(),
                words: vec![
                    word(0, 300, "Ci"),
                    word(350, 700, "sei?"),
                    word(5_000, 5_300, "Sì."),
                ],
            },
            TranscriptionChunkResult {
                text: "Iniziamo.".into(),
                words: vec![word(1_000, 1_600, "Iniziamo.")],
            },
        ];
        for (chunk, result) in state.chunks.iter_mut().zip(results) {
            chunk.status = ChunkStatus::Done;
            chunk.result = Some(result);
        }
        state
    }

    fn turn(start_ms: u32, end_ms: u32, speaker: u32) -> SpeakerTurn {
        SpeakerTurn {
            start_ms,
            end_ms,
            speaker,
        }
    }

    /// The second chunk starts at 10 s: its word, at 1 s in the chunk, is
    /// at 11 s in the recording, in the first speaker's second turn.
    #[test]
    fn with_its_speakers_a_run_has_a_line_for_each_turn() {
        let turns = vec![
            turn(0, 800, 0),
            turn(4_900, 5_400, 1),
            turn(10_900, 11_700, 0),
        ];

        let text = merge_chunks(&run_with_speakers(Some(Speakers::Found(turns)))).text;

        assert_eq!(text, "— Ci sei?\n— Sì.\n— Iniziamo.");
    }

    #[test]
    fn without_its_speakers_a_run_has_one_paragraph() {
        for speakers in [None, Some(Speakers::Failed("out of memory".into()))] {
            let text = merge_chunks(&run_with_speakers(speakers)).text;

            assert_eq!(text, "Ci sei? Sì. Iniziamo.");
        }
    }

    #[test]
    fn a_chunk_without_word_times_stays_on_the_line_before_it() {
        let turns = vec![turn(0, 800, 0), turn(4_900, 5_400, 1)];
        let mut state = run_with_speakers(Some(Speakers::Found(turns)));
        state.chunks[1].result.as_mut().unwrap().words.clear();

        assert_eq!(merge_chunks(&state).text, "— Ci sei?\n— Sì. Iniziamo.");
    }
}
