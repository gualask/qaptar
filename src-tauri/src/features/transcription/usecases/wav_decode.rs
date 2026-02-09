use std::path::Path;

use rubato::Resampler;

use crate::domain::dsp::interleaved_adapter::{
    InterleavedMutSliceAdapter, InterleavedSliceAdapter,
};
use crate::domain::dsp::resampler::create_optional_f32_resampler;
use crate::domain::{AudioSpec, SampleFormat};
use crate::shared::error::{AppError, AppResult};

pub fn load_wav_as_mono_16khz_f32(path: &Path) -> AppResult<Vec<f32>> {
    let mut reader = crate::infrastructure::formats::wav::WavReader::open(path)
        .map_err(|e| AppError::infrastructure("wav open", e.to_string()))?;
    let spec = reader.spec();
    let interleaved = reader
        .read_all_f32_interleaved()
        .map_err(|e| AppError::infrastructure("wav read", e.to_string()))?;

    let frames = interleaved.len() / (spec.channels as usize).max(1);
    let mono = downmix_to_mono(&interleaved, spec.channels as usize, frames);

    let in_spec = AudioSpec {
        sample_rate_hz: spec.sample_rate_hz,
        channels: 1,
        sample_format: SampleFormat::Float32,
    };
    let out_spec = AudioSpec {
        sample_rate_hz: 16_000,
        channels: 1,
        sample_format: SampleFormat::Float32,
    };

    let Some(mut resampler) =
        create_optional_f32_resampler(in_spec, out_spec).map_err(AppError::invalid_input)?
    else {
        return Ok(mono);
    };

    resample_mono_f32(&mut resampler, &mono).map_err(AppError::invalid_input)
}

fn downmix_to_mono(samples: &[f32], channels: usize, frames: usize) -> Vec<f32> {
    if channels <= 1 {
        return samples.to_vec();
    }

    let mut out = Vec::with_capacity(frames);
    for frame in 0..frames {
        let start = frame * channels;
        let end = start + channels;
        let mut sum = 0.0f32;
        for &s in &samples[start..end] {
            sum += s;
        }
        out.push(sum / channels as f32);
    }
    out
}

fn resample_mono_f32(resampler: &mut rubato::Async<f32>, mono: &[f32]) -> Result<Vec<f32>, String> {
    let mut pending: Vec<f32> = mono.to_vec();
    let mut pending_read: usize = 0;
    let mut out: Vec<f32> = Vec::new();
    let channels = 1usize;

    loop {
        let (input_frames_next, output_frames_next) = (
            resampler.input_frames_next(),
            resampler.output_frames_next(),
        );

        let available_samples = pending.len().saturating_sub(pending_read);
        let available_frames = available_samples / channels;
        if available_frames < input_frames_next {
            break;
        }

        let start = pending_read;
        let end = start + input_frames_next * channels;
        let chunk = &pending[start..end];

        let mut tmp_out = vec![0.0f32; output_frames_next * channels];
        let in_adapter = InterleavedSliceAdapter::new(chunk, channels, input_frames_next);
        let mut out_adapter =
            InterleavedMutSliceAdapter::new(tmp_out.as_mut_slice(), channels, output_frames_next);

        let (consumed_frames, produced_frames) = resampler
            .process_into_buffer(&in_adapter, &mut out_adapter, None)
            .map_err(|e| format!("resampler process failed: {e:?}"))?;

        out.extend_from_slice(&tmp_out[..produced_frames * channels]);
        pending_read = start + consumed_frames * channels;

        if pending_read > 1024 * 64 {
            pending.drain(0..pending_read);
            pending_read = 0;
        }
    }

    flush_pending_resample(resampler, &mut pending, &mut pending_read, &mut out)?;
    Ok(out)
}

fn flush_pending_resample(
    resampler: &mut rubato::Async<f32>,
    pending: &mut Vec<f32>,
    pending_read: &mut usize,
    out: &mut Vec<f32>,
) -> Result<(), String> {
    let channels = 1usize;
    let input_frames_next = resampler.input_frames_next();

    let available_samples = pending.len().saturating_sub(*pending_read);
    let available_frames = available_samples / channels;
    if available_frames == 0 {
        return Ok(());
    }

    let missing_frames = input_frames_next.saturating_sub(available_frames);
    pending.extend(std::iter::repeat_n(0.0, missing_frames * channels));

    loop {
        let (input_frames_next, output_frames_next) = (
            resampler.input_frames_next(),
            resampler.output_frames_next(),
        );

        let available_samples = pending.len().saturating_sub(*pending_read);
        let available_frames = available_samples / channels;
        if available_frames < input_frames_next {
            break;
        }

        let start = *pending_read;
        let end = start + input_frames_next * channels;
        let chunk = &pending[start..end];

        let mut tmp_out = vec![0.0f32; output_frames_next * channels];
        let in_adapter = InterleavedSliceAdapter::new(chunk, channels, input_frames_next);
        let mut out_adapter =
            InterleavedMutSliceAdapter::new(tmp_out.as_mut_slice(), channels, output_frames_next);

        let (consumed_frames, produced_frames) = resampler
            .process_into_buffer(&in_adapter, &mut out_adapter, None)
            .map_err(|e| format!("resampler process failed: {e:?}"))?;

        out.extend_from_slice(&tmp_out[..produced_frames * channels]);
        *pending_read = start + consumed_frames * channels;
    }

    Ok(())
}
