//! The speaker of each word: the one heard most over its first 160 ms, as
//! NeMo-Speech.cpp gives it to the words of Nemotron 3's turns
//! (`speaker_for_word_time`).

use super::Word;

/// A word's speaker is the one heard most at its onset...
const WORD_ONSET_MS: i64 = 160;
/// ...else the speaker of the nearest turn this close.
const NEAREST_TURN_MS: i64 = 1_500;

/// Gives each timed word the speaker heard most at its onset, the earlier
/// turn's of two heard as long, else the speaker of the nearest turn close
/// enough; then each word without one that of the word before, and the
/// first words that of the first word with one.
pub(super) fn assign(words: &mut [Word<'_>], turns: &[(i64, i64, u32)]) {
    for word in words.iter_mut() {
        if let Some((start, end)) = word.span {
            word.speaker = speaker_at(turns, start, end.min(start + WORD_ONSET_MS));
        }
    }
    let mut last = None;
    for word in words.iter_mut() {
        last = word.speaker.or(last);
        word.speaker = last;
    }
    let first = words.iter().find_map(|word| word.speaker);
    for word in words.iter_mut().take_while(|word| word.speaker.is_none()) {
        word.speaker = first;
    }
}

fn speaker_at(turns: &[(i64, i64, u32)], start: i64, end: i64) -> Option<u32> {
    most_heard(turns, start, end).or_else(|| nearest(turns, start, end))
}

/// The speaker heard longest during `start..end`, the earlier turn's of two
/// heard as long.
fn most_heard(turns: &[(i64, i64, u32)], start: i64, end: i64) -> Option<u32> {
    let mut heard: Vec<(u32, i64)> = Vec::new();
    for &(turn_start, turn_end, speaker) in turns {
        let overlap = turn_end.min(end) - turn_start.max(start);
        if overlap <= 0 {
            continue;
        }
        match heard.iter_mut().find(|(of, _)| *of == speaker) {
            Some((_, total)) => *total += overlap,
            None => heard.push((speaker, overlap)),
        }
    }
    let mut most: Option<(u32, i64)> = None;
    for &(speaker, total) in &heard {
        if most.is_none_or(|(_, best)| total > best) {
            most = Some((speaker, total));
        }
    }
    most.map(|(speaker, _)| speaker)
}

/// The speaker of the turn nearest to `start..end`, when it is close enough.
fn nearest(turns: &[(i64, i64, u32)], start: i64, end: i64) -> Option<u32> {
    turns
        .iter()
        .map(|&(turn_start, turn_end, speaker)| {
            let distance = if turn_start >= end {
                turn_start - end
            } else {
                start - turn_end
            };
            (distance, speaker)
        })
        .filter(|&(distance, _)| distance <= NEAREST_TURN_MS)
        .min_by_key(|&(distance, _)| distance)
        .map(|(_, speaker)| speaker)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_takes_the_speaker_heard_at_its_onset() {
        // «Buongiorno» lasts a second: the first speaker is heard over its
        // first 160 ms, the second over most of it.
        let mut words = [Word {
            text: "Buongiorno",
            span: Some((1_000, 2_000)),
            speaker: None,
        }];

        assign(&mut words, &[(0, 1_200, 0), (1_160, 2_600, 1)]);

        assert_eq!(words[0].speaker, Some(0));
    }

    #[test]
    fn of_two_speakers_heard_as_long_the_earlier_turn_s_wins() {
        assert_eq!(
            speaker_at(&[(0, 1_000, 3), (100, 1_000, 1)], 200, 360),
            Some(3)
        );
    }
}
