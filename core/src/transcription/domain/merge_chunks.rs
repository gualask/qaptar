//! Joins the chunks of a run into one text: the chunks are cut in a pause
//! and do not overlap, so their texts are only put side by side.

use crate::transcription::domain::{Transcript, TranscriptionRunState};

/// The languages written without spaces between words, whose chunks are
/// joined without one, as Cohere's long-form transcription joins them.
const NO_SPACE_LANGUAGES: [&str; 2] = ["ja", "zh"];

/// The run's text so far: the texts of the chunks that have one, in order,
/// joined by `join_texts`.
pub fn merge_chunks(state: &TranscriptionRunState) -> Transcript {
    let texts = state
        .chunks
        .iter()
        .filter_map(|chunk| Some(chunk.result.as_ref()?.text.as_str()));
    Transcript {
        text: join_texts(&state.base_options.language, texts),
    }
}

/// The texts that say something, in order, joined as Cohere's long-form
/// transcription joins them in `language`.
pub fn join_texts<'a>(language: &str, texts: impl IntoIterator<Item = &'a str>) -> String {
    let separator = if NO_SPACE_LANGUAGES.contains(&language) {
        ""
    } else {
        " "
    };
    texts
        .into_iter()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(separator)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::domain::{
        ChunkStatus, TranscriptionChunkResult, TranscriptionOptions, TranscriptionRunWavRef,
        new_run_state,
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
                chunk.result = Some(TranscriptionChunkResult {
                    text: (*text).into(),
                });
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
}
