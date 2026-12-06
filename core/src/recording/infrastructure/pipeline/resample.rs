use rubato::Resampler;
use rubato::audioadapter_buffers::direct::InterleavedSlice;

use super::AudioPipeline;
use super::output;
use crate::shared::audio::dsp::resampler::{
    RESAMPLER_CHUNK_IN_FRAMES, create_optional_f32_resampler,
};

pub(super) fn create_resampler(
    in_spec: crate::shared::audio::AudioSpec,
    out_spec: crate::shared::audio::AudioSpec,
) -> Result<Option<rubato::Async<f32>>, String> {
    create_optional_f32_resampler(in_spec, out_spec)
}

pub(super) fn process_pending_resample(p: &mut AudioPipeline) -> Result<(), String> {
    let Some(_) = p.resampler else {
        return Ok(());
    };
    let out_channels = p.out_spec.channels as usize;

    loop {
        let (input_frames_next, output_frames_next) = {
            let resampler = p.resampler.as_mut().expect("checked above");
            (
                resampler.input_frames_next(),
                resampler.output_frames_next(),
            )
        };

        let available_samples = p.pending.len().saturating_sub(p.pending_read);
        let available_frames = available_samples / out_channels;
        if available_frames < input_frames_next {
            break;
        }

        let start = p.pending_read;
        let end = start + input_frames_next * out_channels;
        let chunk = &p.pending[start..end];

        p.tmp_interleaved.clear();
        p.tmp_interleaved
            .resize(output_frames_next.saturating_mul(out_channels), 0.0);

        let (consumed_frames, produced_frames) = {
            let resampler = p.resampler.as_mut().expect("checked above");
            let in_adapter = InterleavedSlice::new(chunk, out_channels, input_frames_next)
                .map_err(|e| format!("resampler input: {e}"))?;
            let mut out_adapter = InterleavedSlice::new_mut(
                p.tmp_interleaved.as_mut_slice(),
                out_channels,
                output_frames_next,
            )
            .map_err(|e| format!("resampler output: {e}"))?;
            resampler
                .process_into_buffer(&in_adapter, &mut out_adapter, None)
                .map_err(|e| format!("resampler process failed: {e:?}"))?
        };

        let produced_samples = produced_frames.saturating_mul(out_channels);

        output::write_output_f32_interleaved(
            &mut p.writer,
            p.out_spec,
            &mut p.tmp_pcm16,
            &mut p.dither,
            &p.tmp_interleaved[..produced_samples],
        )?;

        p.pending_read = start + consumed_frames * out_channels;
        compact_pending_if_needed(p);
    }

    Ok(())
}

pub(super) fn flush_pending_resample(p: &mut AudioPipeline) -> Result<(), String> {
    let out_channels = p.out_spec.channels as usize;
    if out_channels == 0 {
        return Ok(());
    }

    let input_frames_next = p
        .resampler
        .as_mut()
        .map(|r| r.input_frames_next())
        .unwrap_or(RESAMPLER_CHUNK_IN_FRAMES);

    let available_samples = p.pending.len().saturating_sub(p.pending_read);
    let available_frames = available_samples / out_channels;
    if available_frames == 0 {
        return Ok(());
    }

    let missing_frames = input_frames_next.saturating_sub(available_frames);
    p.pending
        .extend(std::iter::repeat_n(0.0, missing_frames * out_channels));
    process_pending_resample(p)
}

fn compact_pending_if_needed(p: &mut AudioPipeline) {
    const COMPACT_THRESHOLD: usize = RESAMPLER_CHUNK_IN_FRAMES * 32;
    if p.pending_read < COMPACT_THRESHOLD {
        return;
    }
    p.pending.drain(0..p.pending_read);
    p.pending_read = 0;
}
