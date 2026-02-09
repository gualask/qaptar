use tokenizers::Tokenizer;

use crate::features::transcription::domain::Segment;

const TIME_PRECISION_S: f32 = 0.02;
const MAX_TIMESTAMP_S: f32 = 30.0;

pub fn parse_segments_from_tokens(
    tokens: &[i64],
    tokenizer: &Tokenizer,
) -> Option<Vec<Segment>> {
    let ts0 = tokenizer.token_to_id("<|0.00|>")? as i64;
    let ts_max = ts0 + (MAX_TIMESTAMP_S / TIME_PRECISION_S) as i64;

    let mut segments: Vec<Segment> = Vec::new();
    let mut current_start: Option<f32> = None;
    let mut text_tokens: Vec<u32> = Vec::new();

    for &tok in tokens {
        if tok >= ts0 && tok <= ts_max {
            let t = (tok - ts0) as f32 * TIME_PRECISION_S;
            match current_start {
                None => {
                    current_start = Some(t);
                }
                Some(t0) => {
                    let text = decode_tokens(tokenizer, &text_tokens);
                    if !text.trim().is_empty() {
                        segments.push(Segment {
                            t0_s: t0,
                            t1_s: t,
                            text,
                        });
                    }
                    text_tokens.clear();
                    current_start = Some(t);
                }
            }
            continue;
        }

        if let Ok(u) = u32::try_from(tok) {
            text_tokens.push(u);
        }
    }

    Some(segments)
}

fn decode_tokens(tokenizer: &Tokenizer, tokens: &[u32]) -> String {
    if tokens.is_empty() {
        return String::new();
    }
    tokenizer
        .decode(tokens, true)
        .unwrap_or_else(|_| String::new())
}

