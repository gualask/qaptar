//! The transcript with a line for each speaker's turn, each line starting
//! with an em dash and naming nobody. Who speaks comes from the speaker
//! turns of the whole recording, when each word was said from the model:
//! the turns are cleaned (`turns`), each word takes the speaker heard at
//! its onset (`word_speakers`), then three corrections move the words
//! given to the wrong speaker (`corrections`). Nobody tuned these values
//! on Italian; on a real Italian meeting they left about a dozen breaks
//! inside a sentence in 20 minutes, out of 22.

mod corrections;
mod turns;
mod word_speakers;

use serde::{Deserialize, Serialize};

use corrections::{fix_edges, fix_islands, fix_overlaps};
use turns::cleaned;
use word_speakers::assign;

/// A stretch of the recording in which one speaker talks, in milliseconds
/// from its start. The turns of different speakers may overlap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeakerTurn {
    pub start_ms: u32,
    pub end_ms: u32,
    pub speaker: u32,
}

/// A word of the transcript, and when it was said in the recording when
/// the model could time it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineWord<'a> {
    pub text: &'a str,
    pub span_ms: Option<(u32, u32)>,
}

/// The words in lines, one for each change of speaker, joined within a line
/// by `separator`. A word the model could not time stays on the line of
/// the word before it.
pub fn speaker_lines(words: &[LineWord<'_>], turns: &[SpeakerTurn], separator: &str) -> String {
    let turns = cleaned(turns);
    let mut words: Vec<Word<'_>> = words.iter().map(Word::new).collect();
    assign(&mut words, &turns);
    if words.iter().all(|word| word.speaker.is_some()) {
        fix_islands(&mut words);
        fix_edges(&mut words);
        fix_overlaps(&mut words, &turns);
    }
    lines(&words, separator)
}

struct Word<'a> {
    text: &'a str,
    span: Option<(i64, i64)>,
    speaker: Option<u32>,
}

impl<'a> Word<'a> {
    /// The word, without a speaker yet.
    fn new(word: &LineWord<'a>) -> Self {
        Self {
            text: word.text,
            span: word
                .span_ms
                .map(|(start, end)| (i64::from(start), i64::from(end))),
            speaker: None,
        }
    }

    fn start(&self) -> i64 {
        self.span.map_or(0, |(start, _)| start)
    }

    fn end(&self) -> i64 {
        self.span.map_or(0, |(_, end)| end)
    }

    /// Ends with `.`, `?`, `!` or `…`, closing quotes and brackets aside.
    fn ends_sentence(&self) -> bool {
        self.text
            .trim_end_matches(['\'', '"', '”', '»', ')'])
            .ends_with(['.', '?', '!', '…'])
    }

    fn starts_upper(&self) -> bool {
        self.text
            .chars()
            .find(|c| c.is_alphabetic())
            .is_some_and(char::is_uppercase)
    }
}

/// The runs of consecutive words of one speaker, as index ranges.
fn runs(words: &[Word<'_>]) -> Vec<std::ops::Range<usize>> {
    let mut runs: Vec<std::ops::Range<usize>> = Vec::new();
    for (i, word) in words.iter().enumerate() {
        match runs.last_mut() {
            Some(run) if words[run.start].speaker == word.speaker => run.end = i + 1,
            _ => runs.push(i..i + 1),
        }
    }
    runs
}

/// A line for each run, starting with an em dash.
fn lines(words: &[Word<'_>], separator: &str) -> String {
    runs(words)
        .into_iter()
        .map(|run| {
            let texts: Vec<&str> = words[run].iter().map(|word| word.text).collect();
            format!("— {}", texts.join(separator))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(start_ms: u32, end_ms: u32, speaker: u32) -> SpeakerTurn {
        SpeakerTurn {
            start_ms,
            end_ms,
            speaker,
        }
    }

    /// Words of 200 ms each, one after the other with 50 ms between them,
    /// from `start_ms`.
    fn said(start_ms: u32, text: &str) -> Vec<(String, u32, u32)> {
        text.split_whitespace()
            .enumerate()
            .map(|(i, word)| {
                let start = start_ms + i as u32 * 250;
                (word.to_string(), start, start + 200)
            })
            .collect()
    }

    fn lines(words: &[(String, u32, u32)], turns: &[SpeakerTurn]) -> Vec<String> {
        let words: Vec<LineWord<'_>> = words
            .iter()
            .map(|(text, start, end)| LineWord {
                text,
                span_ms: Some((*start, *end)),
            })
            .collect();
        speaker_lines(&words, turns, " ")
            .lines()
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn each_change_of_speaker_starts_a_line_with_a_dash() {
        let mut words = said(0, "Ci sei? Ti sento.");
        words.extend(said(3_000, "Sì, ti sento bene."));
        let turns = [turn(0, 1_000, 0), turn(3_000, 4_000, 1)];

        assert_eq!(
            lines(&words, &turns),
            ["— Ci sei? Ti sento.", "— Sì, ti sento bene."]
        );
    }

    #[test]
    fn without_turns_the_transcript_is_one_line() {
        assert_eq!(
            lines(&said(0, "Parla uno solo."), &[]),
            ["— Parla uno solo."]
        );
    }

    #[test]
    fn a_word_far_from_every_turn_stays_on_the_line_of_the_word_before() {
        let mut words = said(0, "Prima frase.");
        words.extend(said(10_000, "eh"));
        words.extend(said(20_000, "Altra frase."));
        let turns = [turn(0, 600, 0), turn(20_000, 20_600, 1)];

        assert_eq!(
            lines(&words, &turns),
            ["— Prima frase. eh", "— Altra frase."]
        );
    }

    #[test]
    fn the_first_words_without_a_speaker_take_that_of_the_first_with_one() {
        let mut words = said(0, "uh");
        words.extend(said(5_000, "Iniziamo pure."));
        let turns = [turn(5_000, 5_600, 0)];

        assert_eq!(lines(&words, &turns), ["— uh Iniziamo pure."]);
    }

    /// «io non ‖ nutro grandi speranze ‖ per ora.»: three words of another
    /// speaker in the middle of a sentence go back to the one saying it.
    #[test]
    fn an_island_in_the_middle_of_a_sentence_goes_back_to_the_speaker() {
        let words = said(0, "io non nutro grandi speranze per ora.");
        let turns = [turn(0, 500, 0), turn(500, 1_250, 1), turn(1_250, 2_000, 0)];

        assert_eq!(
            lines(&words, &turns),
            ["— io non nutro grandi speranze per ora."]
        );
    }

    /// A «Sì.» that ends a sentence is an answer, not an island.
    #[test]
    fn a_short_answer_between_two_sentences_keeps_its_line() {
        let mut words = said(0, "Hai capito?");
        words.extend(said(1_000, "Sì."));
        words.extend(said(1_600, "Bene, andiamo."));
        let turns = [turn(0, 500, 0), turn(950, 1_250, 1), turn(1_550, 2_150, 0)];

        assert_eq!(
            lines(&words, &turns),
            ["— Hai capito?", "— Sì.", "— Bene, andiamo."]
        );
    }

    /// The diarizer changes speaker a word late: «tu» starts the second
    /// speaker's sentence but falls in the first speaker's turn.
    #[test]
    fn the_edge_word_of_a_sentence_goes_to_the_sentence_it_belongs_to() {
        let words = vec![
            ("Va".to_string(), 0, 200),
            ("bene.".to_string(), 250, 450),
            ("E".to_string(), 500, 700),
            ("tu".to_string(), 750, 950),
            ("cosa".to_string(), 1_000, 1_200),
            ("ne".to_string(), 1_250, 1_450),
            ("pensi?".to_string(), 1_500, 1_700),
        ];
        let turns = [turn(0, 1_000, 0), turn(1_000, 1_700, 1)];

        assert_eq!(
            lines(&words, &turns),
            ["— Va bene.", "— E tu cosa ne pensi?"]
        );
    }

    /// The second speaker's «hm» is heard most at the onset of «Cioè», the
    /// word with which the first speaker answers the third: glued to the
    /// first speaker's next words, and said while the first speaker is
    /// heard too, it goes to the first speaker.
    #[test]
    fn an_overlapped_word_glued_to_a_neighbour_heard_over_it_goes_to_it() {
        let mut words = said(0, "Va bene?");
        words.extend(said(2_000, "Cioè domani ci sentiamo."));
        let turns = [
            turn(0, 500, 2),
            turn(1_850, 2_300, 1),
            turn(2_260, 3_000, 0),
        ];

        assert_eq!(
            lines(&words, &turns),
            ["— Va bene?", "— Cioè domani ci sentiamo."]
        );
    }

    #[test]
    fn an_untimed_text_stays_on_the_line_it_comes_after() {
        let words = [
            LineWord {
                text: "Chi parla?",
                span_ms: Some((0, 500)),
            },
            LineWord {
                text: "testo senza tempi",
                span_ms: None,
            },
            LineWord {
                text: "Io.",
                span_ms: Some((3_000, 3_300)),
            },
        ];
        let turns = [turn(0, 600, 0), turn(2_900, 3_400, 1)];

        assert_eq!(
            speaker_lines(&words, &turns, " "),
            "— Chi parla? testo senza tempi\n— Io."
        );
    }

    #[test]
    fn languages_without_spaces_join_a_line_without_them() {
        let words = [
            LineWord {
                text: "はい",
                span_ms: Some((0, 300)),
            },
            LineWord {
                text: "。",
                span_ms: Some((300, 400)),
            },
        ];

        assert_eq!(speaker_lines(&words, &[turn(0, 600, 0)], ""), "— はい。");
    }
}
