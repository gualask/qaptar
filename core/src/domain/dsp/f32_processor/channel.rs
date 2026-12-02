pub(super) fn channel_convert_interleaved(
    input: &[f32],
    in_channels: usize,
    out_channels: usize,
    out: &mut Vec<f32>,
) -> Result<(), String> {
    if in_channels == out_channels {
        out.extend_from_slice(input);
        return Ok(());
    }
    if in_channels == 1 && out_channels == 2 {
        for &x in input {
            out.push(x);
            out.push(x);
        }
        return Ok(());
    }
    if in_channels == 2 && out_channels == 1 {
        if !input.len().is_multiple_of(2) {
            return Err("invalid stereo buffer".to_string());
        }
        for frame in input.as_chunks::<2>().0 {
            out.push((frame[0] + frame[1]) * 0.5);
        }
        return Ok(());
    }
    Err("unsupported channel conversion".to_string())
}
