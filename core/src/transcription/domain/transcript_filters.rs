//! What a run keeps of each chunk's transcript, whatever the model, and
//! the warning the transcript deserves.

use super::{EngineWarning, TimedWord, Transcript};

/// Below this length a chunk may hold no words: a single mark can be all
/// that was said, and an empty transcript is expected.
const MIN_AUDIO_WITH_WORDS_S: f32 = 3.0;

/// A block the model writes over and over is a loop, and not something said
/// more than once, from this many copies...
const MIN_LOOP_COPIES: usize = 3;
/// ...that span at least this many characters: about the 32 tokens that
/// transcribe.cpp asks of the loops it drops itself, for other models, from
/// a decode that ran out of room.
const MIN_LOOP_SPAN_CHARS: usize = 100;

/// What the run keeps of a transcript the engine cut short: the text up to
/// the first copy of the block the model began to repeat, when it did, and
/// the words of that text. A model in a loop writes on until the engine
/// stops it, and what it writes once the loop has begun no longer follows
/// the audio.
pub fn without_loop(transcript: Transcript) -> Transcript {
    let chars: Vec<char> = transcript.text.chars().collect();
    let Some((start, block)) = first_loop(&chars) else {
        return transcript;
    };
    let mut end = start + block;
    // A copy that ends inside a word keeps the word whole.
    let next_block = &chars[end..(end + block).min(chars.len())];
    if !chars[end - 1].is_whitespace()
        && let Some(rest_of_word) = next_block.iter().position(|c| c.is_whitespace())
    {
        end += rest_of_word;
    }
    let kept: String = chars[..end].iter().collect();
    let text = kept.trim_end().to_string();
    let words = words_of(transcript.words, &text);
    Transcript { text, words }
}

/// The first words, as long as they are no more than `text`: what is left
/// of a transcript's words once its text is cut. Counts letters and marks,
/// not spaces, so that it holds in languages without them.
fn words_of(words: Vec<TimedWord>, text: &str) -> Vec<TimedWord> {
    let marks = |text: &str| text.chars().filter(|c| !c.is_whitespace()).count();
    let mut left = marks(text);
    words
        .into_iter()
        .take_while(|word| {
            let length = marks(&word.text);
            let fits = length <= left;
            left = left.saturating_sub(length);
            fits
        })
        .collect()
}

/// Where the first loop starts and how long its block is, in characters:
/// the earliest stretch that repeats itself block after block for
/// `MIN_LOOP_COPIES` copies and `MIN_LOOP_SPAN_CHARS`, with the shortest
/// block that repeats from there.
fn first_loop(chars: &[char]) -> Option<(usize, usize)> {
    (1..=chars.len() / MIN_LOOP_COPIES)
        .filter_map(|block| Some((loop_start(chars, block)?, block)))
        .min_by_key(|&(start, _)| start)
}

/// Where the earliest stretch that repeats itself every `block` characters
/// starts, when one is long enough to be a loop.
fn loop_start(chars: &[char], block: usize) -> Option<usize> {
    let span = MIN_LOOP_SPAN_CHARS.max(MIN_LOOP_COPIES * block);
    // The characters in a row, from `at` on, equal to the one a block
    // later: with the block they repeat, the stretch that loops.
    let mut repeating = 0;
    let mut start = None;
    for at in (0..chars.len() - block).rev() {
        repeating = if chars[at] == chars[at + block] {
            repeating + 1
        } else {
            0
        };
        if repeating + block >= span {
            start = Some(at);
        }
    }
    start
}

/// The transcript the run keeps of a chunk in which speech was heard, and
/// the warning it deserves. On audio long enough to hold words, a
/// transcript of punctuation alone says nothing and is dropped, without a
/// warning; an empty one is kept, and is suspicious.
pub fn filter_transcript(
    transcript: Transcript,
    audio_s: f32,
) -> (Transcript, Option<EngineWarning>) {
    if audio_s < MIN_AUDIO_WITH_WORDS_S {
        return (transcript, None);
    }
    let text = transcript.text.trim();
    if text.is_empty() {
        let warning = EngineWarning::SuspiciousTranscript {
            details: format!("empty, {audio_s:.1} s of audio"),
        };
        return (transcript, Some(warning));
    }
    if text.chars().any(char::is_alphanumeric) {
        return (transcript, None);
    }
    (Transcript::default(), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text kept, and the warning's details if there is one.
    fn filtered(text: &str, audio_s: f32) -> (String, Option<String>) {
        let (kept, warning) = filter_transcript(Transcript::from(text), audio_s);
        let details = warning.map(|warning| match warning {
            EngineWarning::SuspiciousTranscript { details } => details,
            other => panic!("not the filter's warning: {other}"),
        });
        (kept.text, details)
    }

    fn kept_without_loop(text: &str) -> String {
        without_loop(Transcript::from(text)).text
    }

    /// The model leaves a loop for another, or for scraps of words: the cut
    /// is where the first one begins. The word the copy ends in stays whole:
    /// here the loop is found from the last letter of «deve», which the
    /// block ends with too.
    #[test]
    fn a_transcript_is_cut_after_the_first_copy_of_what_it_began_to_repeat() {
        let said = "Il quadro di formazione è pronto, resta da capire chi deve";
        let looped = format!(
            "{said}{} di questo pre di pre di di{}",
            " di pagare il precoce".repeat(28),
            " di".repeat(150)
        );

        assert_eq!(
            kept_without_loop(&looped),
            format!("{said} di pagare il precoce")
        );
    }

    #[test]
    fn three_copies_of_a_long_block_are_a_loop() {
        let said = "A maggio abbiamo sbagliato,";
        let block = " i due sono già partiti, i due sono in partiti, i due vengono trovati,";
        let looped = format!("{said}{} i due sono", block.repeat(3));

        assert_eq!(kept_without_loop(&looped), format!("{said}{block}"));
    }

    #[test]
    fn a_loop_is_found_in_a_language_written_without_spaces() {
        let looped = format!("今日はありがとう{}", "ございます".repeat(30));

        assert_eq!(kept_without_loop(&looped), "今日はありがとうございます");
    }

    #[test]
    fn what_is_said_a_few_times_is_not_a_loop() {
        for said in [
            "No, no, no, no, no. Grazie mille, grazie mille, grazie mille.",
            "La preghiamo di attendere. La preghiamo di attendere. La preghiamo di attendere.",
            "il, il, i, i, il conto, il, i, il conto, il, di, marvi, i, il, il, il, con, di",
            "",
        ] {
            assert_eq!(kept_without_loop(said), said);
        }
    }

    #[test]
    fn only_punctuation_on_three_seconds_or_more_is_dropped_without_a_warning() {
        assert_eq!(filtered(" . , ", 3.0), (String::new(), None));
        assert_eq!(filtered(".", 2.9), (".".into(), None), "too short to judge");
        assert_eq!(filtered("Sì.", 30.0), ("Sì.".into(), None));
    }

    #[test]
    fn an_empty_transcript_of_three_seconds_or_more_is_kept_with_a_warning() {
        assert_eq!(
            filtered("  ", 30.0),
            ("  ".into(), Some("empty, 30.0 s of audio".into()))
        );
        assert_eq!(
            filtered("", 2.9),
            (String::new(), None),
            "too short to judge"
        );
    }

    fn timed(text: &str) -> Vec<TimedWord> {
        text.split_whitespace()
            .enumerate()
            .map(|(i, word)| TimedWord {
                start_ms: i as u32 * 300,
                end_ms: i as u32 * 300 + 250,
                text: word.into(),
            })
            .collect()
    }

    #[test]
    fn a_transcript_cut_at_a_loop_keeps_the_words_of_the_text_it_keeps() {
        let looped = format!(
            "Resta da capire chi deve{}",
            " di pagare il conto".repeat(10)
        );

        let kept = without_loop(Transcript {
            words: timed(&looped),
            text: looped,
        });

        let words: Vec<&str> = kept.words.iter().map(|word| word.text.as_str()).collect();
        assert_eq!(kept.text, "Resta da capire chi deve di pagare il conto");
        assert_eq!(words.join(" "), kept.text);
    }

    #[test]
    fn a_dropped_transcript_takes_its_words_with_it() {
        let marks = Transcript {
            text: " . , ".into(),
            words: timed(". ,"),
        };

        let (kept, _) = filter_transcript(marks, 3.0);

        assert_eq!(kept, Transcript::default());
    }
}
