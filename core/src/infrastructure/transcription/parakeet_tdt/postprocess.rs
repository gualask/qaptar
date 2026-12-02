use crate::features::transcription::domain::Segment;

use super::audio::{ENCODER_STRIDE, HOP_LENGTH, SAMPLE_RATE_HZ};
use super::vocab::Vocabulary;

const PUNCT_NO_LEADING_SPACE: &[char] = &['.', ',', '!', '?', ';', ':', ')'];

pub(crate) fn decode_text_and_segments(
    vocab: &Vocabulary,
    tokens: &[usize],
    frame_indices: &[usize],
    return_timestamps: bool,
) -> (String, Option<Vec<Segment>>) {
    if tokens.is_empty() || frame_indices.is_empty() {
        return (String::new(), return_timestamps.then_some(Vec::new()));
    }

    let mut raw_text = String::new();
    let mut words: Vec<Segment> = Vec::new();
    let mut current_word = String::new();
    let mut current_start = 0.0f32;
    let mut current_end = 0.0f32;

    for (i, &token_id) in tokens.iter().enumerate() {
        let Some(token_text) = vocab.id_to_text(token_id) else {
            continue;
        };
        if token_text.starts_with('<') && token_text.ends_with('>') && token_text != "<unk>" {
            continue;
        }
        let frame = frame_indices.get(i).copied().unwrap_or(0);
        let next_frame = frame_indices
            .get(i + 1)
            .copied()
            .unwrap_or(frame.saturating_add(1));
        let start = (frame * ENCODER_STRIDE * HOP_LENGTH) as f32 / SAMPLE_RATE_HZ as f32;
        let end = (next_frame * ENCODER_STRIDE * HOP_LENGTH) as f32 / SAMPLE_RATE_HZ as f32;

        let display_text = token_text.replace('▁', " ");
        raw_text.push_str(&display_text);

        if !return_timestamps {
            continue;
        }

        let starts_word = token_text.starts_with('▁');
        if starts_word && !current_word.is_empty() {
            words.push(Segment {
                t0_s: current_start,
                t1_s: current_end.max(current_start + 0.01),
                text: current_word.clone(),
            });
            current_word.clear();
        }

        let token_piece = token_text.trim_start_matches('▁');
        if token_piece.is_empty() {
            continue;
        }
        if current_word.is_empty() {
            current_start = start;
        }
        current_end = end;
        current_word.push_str(token_piece);
    }

    if return_timestamps && !current_word.is_empty() {
        words.push(Segment {
            t0_s: current_start,
            t1_s: current_end.max(current_start + 0.01),
            text: current_word,
        });
    }

    if return_timestamps {
        let merged = merge_punctuation_words(words);
        let merged_text = merged
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        (normalize_text(&merged_text), Some(merged))
    } else {
        (normalize_text(&raw_text), None)
    }
}

fn normalize_text(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return collapsed;
    }

    let mut out = String::with_capacity(collapsed.len());
    for ch in collapsed.chars() {
        if PUNCT_NO_LEADING_SPACE.contains(&ch) && out.ends_with(' ') {
            out.pop();
        }
        out.push(ch);
    }
    out.trim().to_string()
}

fn merge_punctuation_words(mut words: Vec<Segment>) -> Vec<Segment> {
    if words.is_empty() {
        return words;
    }
    for w in &mut words {
        w.text = normalize_text(&w.text);
    }
    let mut merged: Vec<Segment> = Vec::with_capacity(words.len());
    for word in words {
        let is_punct = word.text.chars().count() == 1
            && word
                .text
                .chars()
                .all(|c| PUNCT_NO_LEADING_SPACE.contains(&c));
        if is_punct {
            if let Some(last) = merged.last_mut() {
                last.text.push_str(&word.text);
                last.t1_s = word.t1_s.max(last.t1_s);
                continue;
            }
        }
        if !word.text.is_empty() {
            merged.push(word);
        }
    }
    merged
}
