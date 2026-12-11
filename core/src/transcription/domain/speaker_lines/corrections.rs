//! The three corrections of mlx-meeting-transcriber, which pairs Cohere
//! Transcribe 2 with Nemotron 3 too (`speaker_turns.py`): islands, sentence
//! edges and overlapped words.

use super::{Word, runs};

/// An island is a run of another speaker's words inside one speaker's
/// words that goes back to that speaker: at most so many words, so long,
/// after and before so short a pause, when it does not end a sentence...
const MAX_ISLAND_WORDS: usize = 2;
const MAX_ISLAND_MS: i64 = 1_000;
const MAX_ISLAND_PAUSE_MS: i64 = 300;
/// ...or in the middle of a sentence, up to these.
const MAX_MID_SENTENCE_ISLAND_WORDS: usize = 4;
const MAX_MID_SENTENCE_ISLAND_PAUSE_MS: i64 = 500;
/// The words at the edge of a sentence given to the next or the previous
/// speaker, moved back to the sentence they belong to: at most so many, so
/// long, across so short a pause.
const MAX_EDGE_WORDS: usize = 3;
const MAX_EDGE_MS: i64 = 1_500;
const MAX_EDGE_PAUSE_MS: i64 = 600;
/// An island's words glued to a neighbour go to it when it is heard during
/// at least this share of them.
const MIN_OVERLAP_SHARE: f64 = 0.5;

fn all_timed(words: &[Word<'_>], indices: impl IntoIterator<Item = usize>) -> bool {
    indices.into_iter().all(|i| words[i].span.is_some())
}

fn give(words: &mut [Word<'_>], run: std::ops::Range<usize>, speaker: Option<u32>) {
    for word in &mut words[run] {
        word.speaker = speaker;
    }
}

/// A run of another speaker's words between two runs of one speaker goes
/// back to that speaker when it is short and close to them: a boundary
/// error, or the turn the diarizer makes of a «sì» said over someone.
pub(super) fn fix_islands(words: &mut [Word<'_>]) {
    let runs = runs(words);
    for i in 1..runs.len().saturating_sub(1) {
        let (before, run, after) = (runs[i - 1].clone(), runs[i].clone(), runs[i + 1].clone());
        if is_island(words, before.clone(), run.clone(), after) {
            let speaker = words[before.start].speaker;
            give(words, run, speaker);
        }
    }
}

fn is_island(
    words: &[Word<'_>],
    before: std::ops::Range<usize>,
    run: std::ops::Range<usize>,
    after: std::ops::Range<usize>,
) -> bool {
    if words[before.start].speaker != words[after.start].speaker
        || run.len() > MAX_MID_SENTENCE_ISLAND_WORDS
        || !all_timed(
            words,
            [before.end - 1, after.start].into_iter().chain(run.clone()),
        )
    {
        return false;
    }
    let (first, last) = (&words[run.start], &words[run.end - 1]);
    if last.end() - first.start() > MAX_ISLAND_MS {
        return false;
    }
    let pause =
        (first.start() - words[before.end - 1].end()).max(words[after.start].start() - last.end());
    if run.len() <= MAX_ISLAND_WORDS && pause <= MAX_ISLAND_PAUSE_MS && !last.ends_sentence() {
        return true;
    }
    let mid_sentence = !words[before.end - 1].ends_sentence() && !first.starts_upper();
    mid_sentence && pause <= MAX_MID_SENTENCE_ISLAND_PAUSE_MS
}

/// Where the speaker changes one to three words from a sentence's end,
/// those words go to the speaker of the sentence they belong to: the
/// diarizer often changes a few tenths of a second early or late.
pub(super) fn fix_edges(words: &mut [Word<'_>]) {
    let runs = runs(words);
    let mut moved = vec![false; words.len()];
    for pair in runs.windows(2) {
        let (a, b) = (pair[0].clone(), pair[1].clone());
        if moved[a.end - 1] || moved[b.start] {
            continue;
        }
        if let Some((range, speaker)) = edge_words(words, a, b) {
            moved[range.clone()].fill(true);
            give(words, range, speaker);
        }
    }
}

/// The edge words to move between run `a` and the next run `b`, and the
/// speaker they go to: none when the sentence does not start in `a` or end
/// in `b`, and none when either way would do.
fn edge_words(
    words: &[Word<'_>],
    a: std::ops::Range<usize>,
    b: std::ops::Range<usize>,
) -> Option<(std::ops::Range<usize>, Option<u32>)> {
    if words[a.end - 1].ends_sentence() || words[b.start].starts_upper() {
        return None;
    }
    let (range, speaker) = match (tail(words, &a, &b), head(words, &a, &b)) {
        (Some(k), None) => (b.start..b.start + k, words[a.start].speaker),
        (None, Some(m)) => (a.end - m..a.end, words[b.start].speaker),
        _ => return None,
    };
    movable(words, &a, &b, &range).then_some((range, speaker))
}

/// How many of `b`'s first words end the sentence that starts in `a`.
fn tail(
    words: &[Word<'_>],
    a: &std::ops::Range<usize>,
    b: &std::ops::Range<usize>,
) -> Option<usize> {
    let sentence_starts_in_a =
        words[a.start].starts_upper() || words[a.start..a.end - 1].iter().any(Word::ends_sentence);
    (1..=MAX_EDGE_WORDS.min(b.len().saturating_sub(1)))
        .find(|&k| words[b.start + k - 1].ends_sentence())
        .filter(|&k| words[b.start + k].starts_upper() && sentence_starts_in_a)
}

/// How many of `a`'s last words start the sentence that ends in `b`.
fn head(
    words: &[Word<'_>],
    a: &std::ops::Range<usize>,
    b: &std::ops::Range<usize>,
) -> Option<usize> {
    let sentence_ends_in_b = words[b.clone()].iter().any(Word::ends_sentence);
    (1..=MAX_EDGE_WORDS.min(a.len().saturating_sub(1)))
        .find(|&m| words[a.end - m - 1].ends_sentence())
        .filter(|&m| words[a.end - m].starts_upper() && sentence_ends_in_b)
}

/// Whether the edge words in `range` are timed, short enough and close
/// enough to the other run to move.
fn movable(
    words: &[Word<'_>],
    a: &std::ops::Range<usize>,
    b: &std::ops::Range<usize>,
    range: &std::ops::Range<usize>,
) -> bool {
    all_timed(words, [a.end - 1, b.start].into_iter().chain(range.clone()))
        && words[range.end - 1].end() - words[range.start].start() <= MAX_EDGE_MS
        && words[b.start].start() - words[a.end - 1].end() <= MAX_EDGE_PAUSE_MS
}

/// A run of one or two words glued to a neighbour, without a sentence's end
/// between them, goes to that neighbour when the diarizer hears it during
/// them too: the «hm» of one speaker just as another resumes. Every move is
/// decided before any is made.
pub(super) fn fix_overlaps(words: &mut [Word<'_>], turns: &[(i64, i64, u32)]) {
    let runs = runs(words);
    let moves: Vec<_> = (0..runs.len())
        .filter_map(|r| Some((runs[r].clone(), overlap_speaker(words, turns, &runs, r)?)))
        .collect();
    for (run, speaker) in moves {
        give(words, run, Some(speaker));
    }
}

/// The speaker of a neighbour that run `r` is glued to and heard during it,
/// the next run's first; none when the run is not short.
fn overlap_speaker(
    words: &[Word<'_>],
    turns: &[(i64, i64, u32)],
    runs: &[std::ops::Range<usize>],
    r: usize,
) -> Option<u32> {
    let run = &runs[r];
    if run.len() > MAX_ISLAND_WORDS
        || !all_timed(words, run.clone())
        || words[run.end - 1].end() - words[run.start].start() > MAX_ISLAND_MS
    {
        return None;
    }
    let (first, last) = (&words[run.start], &words[run.end - 1]);
    let next = runs
        .get(r + 1)
        .filter(|next| glued(last, &words[next.start]));
    let previous = r
        .checked_sub(1)
        .map(|p| &runs[p])
        .filter(|previous| glued(&words[previous.end - 1], first));
    [next, previous]
        .into_iter()
        .flatten()
        .find_map(|neighbour| {
            let speaker = words[neighbour.start].speaker?;
            (heard_share(turns, speaker, first.start(), last.end()) >= MIN_OVERLAP_SHARE)
                .then_some(speaker)
        })
}

/// Whether `later` follows `earlier` across an island's pause at most,
/// without a sentence's end between them.
fn glued(earlier: &Word<'_>, later: &Word<'_>) -> bool {
    earlier.span.is_some()
        && later.span.is_some()
        && !earlier.ends_sentence()
        && later.start() - earlier.end() <= MAX_ISLAND_PAUSE_MS
}

/// The share of `start..end` in which the speaker's turns are heard.
fn heard_share(turns: &[(i64, i64, u32)], speaker: u32, start: i64, end: i64) -> f64 {
    if end <= start {
        return 0.0;
    }
    let mut covered = 0;
    let mut until = start;
    for &(turn_start, turn_end, of) in turns {
        if of != speaker {
            continue;
        }
        let from = turn_start.max(until);
        let to = turn_end.min(end);
        if to > from {
            covered += to - from;
            until = to;
        }
    }
    covered as f64 / (end - start) as f64
}
