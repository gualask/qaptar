//! The speaker turns cleaned as NVIDIA's NeMo-Speech.cpp cleans those of
//! Nemotron 3 (`DiarSegmentationCfg`, `src/asr/diar/diar_pipeline.h`:
//! NeMo's values for Sortformer v2 on CallHome).

use super::SpeakerTurn;

/// How much earlier a turn starts and later it ends once cleaned...
const PAD_BEFORE_MS: i64 = 229;
const PAD_AFTER_MS: i64 = 79;
/// ...the pauses of one speaker shorter than this are filled...
const MIN_PAUSE_MS: i64 = 296;
/// ...and the turns shorter than this dropped.
const MIN_TURN_MS: i64 = 511;

/// The turns of each speaker padded, with the short pauses filled and the
/// short turns dropped, in this order.
pub(super) fn cleaned(turns: &[SpeakerTurn]) -> Vec<(i64, i64, u32)> {
    let mut speakers: Vec<u32> = turns.iter().map(|turn| turn.speaker).collect();
    speakers.sort_unstable();
    speakers.dedup();
    let mut out = Vec::new();
    for speaker in speakers {
        let padded = turns
            .iter()
            .filter(|turn| turn.speaker == speaker)
            .map(padded);
        out.extend(
            filled(padded.collect())
                .into_iter()
                .filter(|(start, end)| end - start >= MIN_TURN_MS)
                .map(|(start, end)| (start, end, speaker)),
        );
    }
    out.sort_unstable();
    out
}

/// The turn's span, starting earlier and ending later.
fn padded(turn: &SpeakerTurn) -> (i64, i64) {
    (
        (i64::from(turn.start_ms) - PAD_BEFORE_MS).max(0),
        i64::from(turn.end_ms) + PAD_AFTER_MS,
    )
}

/// One speaker's spans in order, joined across the short pauses.
fn filled(mut spans: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    spans.sort_unstable();
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (start, end) in spans {
        match merged.last_mut() {
            Some(last) if start - last.1 < MIN_PAUSE_MS => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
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

    /// Padded by 229 ms before and 79 after, a turn of 200 ms still lasts
    /// less than 511: it goes; one of 300 ms stays.
    #[test]
    fn a_turn_shorter_than_about_0_2_seconds_is_dropped() {
        assert_eq!(cleaned(&[turn(1_000, 1_200, 1)]), []);
        assert_eq!(cleaned(&[turn(1_000, 1_300, 1)]), [(771, 1_379, 1)]);
    }

    /// With the padding, pauses up to 0.6 s are filled.
    #[test]
    fn a_short_pause_of_one_speaker_is_filled_and_a_longer_one_kept() {
        let short = cleaned(&[turn(1_000, 2_000, 0), turn(2_500, 3_000, 0)]);
        let long = cleaned(&[turn(1_000, 2_000, 0), turn(2_700, 3_000, 0)]);

        assert_eq!(short, [(771, 3_079, 0)]);
        assert_eq!(long, [(771, 2_079, 0), (2_471, 3_079, 0)]);
    }
}
