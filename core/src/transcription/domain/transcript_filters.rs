//! What a run keeps of each chunk's transcript, whatever the model, and
//! the warning the transcript deserves.

use super::{EngineWarning, Transcript};

/// Below this length a chunk may hold no words: a single mark can be all
/// that was said, and an empty transcript is expected.
const MIN_AUDIO_WITH_WORDS_S: f32 = 3.0;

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
    let dropped = Transcript {
        text: String::new(),
    };
    (dropped, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text kept, and the warning's details if there is one.
    fn filtered(text: &str, audio_s: f32) -> (String, Option<String>) {
        let (kept, warning) = filter_transcript(Transcript { text: text.into() }, audio_s);
        let details = warning.map(|warning| match warning {
            EngineWarning::SuspiciousTranscript { details } => details,
            other => panic!("not the filter's warning: {other}"),
        });
        (kept.text, details)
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
}
