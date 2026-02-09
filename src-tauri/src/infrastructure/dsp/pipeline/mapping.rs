pub(super) fn append_channel_mapped_interleaved(
    dst: &mut Vec<f32>,
    input: &[f32],
    in_channels: usize,
    out_channels: usize,
) {
    if in_channels == 0 || out_channels == 0 {
        return;
    }
    if !input.len().is_multiple_of(in_channels) {
        return;
    }

    let frames = input.len() / in_channels;
    dst.reserve(frames.saturating_mul(out_channels));

    for frame in 0..frames {
        let base = frame * in_channels;
        match (in_channels, out_channels) {
            (a, b) if a == b => dst.extend_from_slice(&input[base..base + out_channels]),
            (_, 1) => {
                let mut sum = 0.0f32;
                for c in 0..in_channels {
                    sum += input[base + c];
                }
                dst.push(sum / in_channels as f32);
            }
            (1, _) => {
                let v = input[base];
                for _ in 0..out_channels {
                    dst.push(v);
                }
            }
            _ => {
                let copy = in_channels.min(out_channels);
                for c in 0..copy {
                    dst.push(input[base + c]);
                }
                for _ in copy..out_channels {
                    dst.push(0.0);
                }
            }
        }
    }
}
