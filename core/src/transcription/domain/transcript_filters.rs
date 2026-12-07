//! What a run keeps of each chunk, whatever the model: a transcript of
//! punctuation alone is dropped.

/// Below this length a chunk keeps even a punctuation-only transcript: on so
/// little audio a single mark can be all that was said.
const MIN_AUDIO_TO_DROP_S: f32 = 3.0;

/// Whether a chunk's transcript is punctuation alone, on audio long enough
/// that it says nothing: such a transcript is dropped.
pub fn is_punctuation_only(text: &str, audio_s: f32) -> bool {
    if audio_s < MIN_AUDIO_TO_DROP_S {
        return false;
    }
    let text = text.trim();
    !text.is_empty() && !text.chars().any(char::is_alphanumeric)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_punctuation_on_three_seconds_or_more_is_dropped() {
        assert!(is_punctuation_only(" . , ", 3.0));
        assert!(!is_punctuation_only(".", 2.9), "too short to judge");
        assert!(!is_punctuation_only("Sì.", 30.0));
        assert!(!is_punctuation_only("  ", 30.0), "nothing to drop");
    }
}
