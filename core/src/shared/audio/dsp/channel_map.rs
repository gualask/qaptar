//! Converts interleaved frames between channel counts: the one rule for the
//! WAV a capture writes, the microphone mixed into it and the mono a
//! transcription reads.
//!
//! - Mono plays on the front left and right at full level.
//! - Quad, 5.1 and 7.1 fold into stereo: the centre and the surrounds at
//!   -3 dB, the LFE dropped, each side then scaled so a full-scale input
//!   cannot clip, even in a PCM16 WAV.
//! - Mono out is the average of the stereo downmix.
//! - Any other count keeps its first two channels, the front left and right
//!   in every layout.
//! - Any other pair keeps the channels both layouts share and leaves the
//!   rest silent.
//!
//! Each count is read in Microsoft's standard speaker order for it
//! (`KSAUDIO_SPEAKER_QUAD`, `_5POINT1` or `_5POINT1_SURROUND`,
//! `_7POINT1_SURROUND`), where channels follow their `dwChannelMask` bits:
//! front left, front right, centre, LFE, back left and right, side left and
//! right. Microsoft documents no order for 3, 5 or 7 channels.

use std::f32::consts::FRAC_1_SQRT_2 as MINUS_3DB;

/// Each channel's weight in the left and right of a stereo downmix.
fn stereo_weights(channels: usize) -> Option<&'static [(f32, f32)]> {
    const L: (f32, f32) = (1., 0.);
    const R: (f32, f32) = (0., 1.);
    const CENTRE: (f32, f32) = (MINUS_3DB, MINUS_3DB);
    const LFE: (f32, f32) = (0., 0.);
    const SURROUND_L: (f32, f32) = (MINUS_3DB, 0.);
    const SURROUND_R: (f32, f32) = (0., MINUS_3DB);
    Some(match channels {
        2 => &[L, R],
        4 => &[L, R, SURROUND_L, SURROUND_R],
        6 => &[L, R, CENTRE, LFE, SURROUND_L, SURROUND_R],
        8 => &[
            L, R, CENTRE, LFE, SURROUND_L, SURROUND_R, SURROUND_L, SURROUND_R,
        ],
        _ => return None,
    })
}

/// One frame folded into stereo; a layout without known weights keeps its
/// front left and right.
fn downmix_to_stereo(frame: &[f32]) -> (f32, f32) {
    let Some(weights) = stereo_weights(frame.len()) else {
        return (frame[0], frame[1]);
    };
    let (mut left, mut right, mut left_total, mut right_total) = (0., 0., 0., 0.);
    for (&sample, &(to_left, to_right)) in frame.iter().zip(weights) {
        left += sample * to_left;
        right += sample * to_right;
        left_total += to_left;
        right_total += to_right;
    }
    (left / left_total, right / right_total)
}

/// Appends `input`'s whole frames, of `in_channels` each, to `dst` as frames
/// of `out_channels`; a trailing partial frame is ignored, and nothing is
/// appended when either count is 0.
pub fn append_mapped(dst: &mut Vec<f32>, input: &[f32], in_channels: usize, out_channels: usize) {
    if in_channels == 0 || out_channels == 0 {
        return;
    }
    let frames = input.chunks_exact(in_channels);
    dst.reserve(frames.len().saturating_mul(out_channels));
    for frame in frames {
        match (in_channels, out_channels) {
            (a, b) if a == b => dst.extend_from_slice(frame),
            (1, _) => {
                let fronts = out_channels.min(2);
                dst.extend(std::iter::repeat_n(frame[0], fronts));
                dst.extend(std::iter::repeat_n(0., out_channels - fronts));
            }
            (_, 1) => {
                let (left, right) = downmix_to_stereo(frame);
                dst.push((left + right) / 2.);
            }
            (_, 2) => {
                let (left, right) = downmix_to_stereo(frame);
                dst.extend([left, right]);
            }
            _ => {
                let shared = in_channels.min(out_channels);
                dst.extend_from_slice(&frame[..shared]);
                dst.extend(std::iter::repeat_n(0., out_channels - shared));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapped(input: &[f32], in_channels: usize, out_channels: usize) -> Vec<f32> {
        let mut out = Vec::new();
        append_mapped(&mut out, input, in_channels, out_channels);
        out
    }

    fn assert_close(actual: &[f32], expected: &[f32]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?}");
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 1e-6, "{actual:?} != {expected:?}");
        }
    }

    #[test]
    fn the_same_layout_is_copied() {
        assert_eq!(mapped(&[0.1, 0.2, 0.3, 0.4], 2, 2), [0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn mono_plays_on_the_fronts_at_full_level() {
        assert_eq!(mapped(&[0.5, -0.25], 1, 2), [0.5, 0.5, -0.25, -0.25]);
        assert_eq!(mapped(&[0.5], 1, 6), [0.5, 0.5, 0., 0., 0., 0.]);
    }

    #[test]
    fn stereo_to_mono_is_the_average() {
        assert_eq!(mapped(&[1., 0., 0.5, 0.5], 2, 1), [0.5, 0.5]);
    }

    #[test]
    fn a_microphone_array_folds_into_stereo() {
        // Four channels are a quad layout: the back pair joins each side.
        let total = 1. + MINUS_3DB;
        assert_close(&mapped(&[0.4, 0.2, 0.4, 0.2], 4, 2), &[0.4, 0.2]);
        assert_close(&mapped(&[1., 0., 0., 0.], 4, 2), &[1. / total, 0.]);
    }

    #[test]
    fn five_one_keeps_the_centre_and_drops_the_lfe() {
        let total = 1. + 2. * MINUS_3DB;
        // FL FR FC LFE SL SR: speech on the centre reaches both sides.
        let centre = mapped(&[0., 0., 1., 0., 0., 0.], 6, 2);
        assert_close(&centre, &[MINUS_3DB / total, MINUS_3DB / total]);
        assert_eq!(mapped(&[0., 0., 0., 1., 0., 0.], 6, 2), [0., 0.]);
    }

    #[test]
    fn a_full_scale_surround_frame_does_not_clip() {
        for channels in [4, 6, 8] {
            let loud = mapped(&vec![1.; channels], channels, 2);
            assert!(
                loud.iter().all(|s| s.abs() <= 1. + 1e-6),
                "{channels}: {loud:?}"
            );
        }
    }

    #[test]
    fn a_count_without_a_standard_layout_keeps_its_fronts() {
        for channels in [3, 5, 7, 10] {
            let frame: Vec<f32> = (0..channels).map(|c| c as f32).collect();
            assert_eq!(mapped(&frame, channels, 2), [0., 1.]);
            assert_eq!(mapped(&frame, channels, 1), [0.5]);
        }
    }

    #[test]
    fn other_pairs_keep_the_shared_channels() {
        assert_eq!(mapped(&[0.1, 0.2], 2, 4), [0.1, 0.2, 0., 0.]);
        assert_eq!(
            mapped(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6], 6, 4),
            [0.1, 0.2, 0.3, 0.4]
        );
    }

    #[test]
    fn a_partial_frame_or_no_channels_appends_nothing_of_it() {
        assert_eq!(mapped(&[0.1, 0.2, 0.3], 2, 2), [0.1, 0.2]);
        assert!(mapped(&[0.1], 0, 2).is_empty());
        assert!(mapped(&[0.1], 1, 0).is_empty());
    }
}
