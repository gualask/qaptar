pub const RESAMPLER_CHUNK_IN_FRAMES: usize = 1024;

pub fn create_optional_f32_resampler(
    in_spec: crate::shared::audio::AudioSpec,
    out_spec: crate::shared::audio::AudioSpec,
) -> Result<Option<rubato::Async<f32>>, String> {
    if in_spec.sample_rate_hz == out_spec.sample_rate_hz {
        return Ok(None);
    }

    let ratio = out_spec.sample_rate_hz as f64 / in_spec.sample_rate_hz as f64;
    let params = rubato::SincInterpolationParameters {
        sinc_len: 256,
        f_cutoff: Some(0.95),
        oversampling_factor: 128,
        interpolation: rubato::SincInterpolationType::Cubic,
        window: rubato::WindowFunction::BlackmanHarris2,
    };

    Ok(Some(
        rubato::Async::<f32>::new_sinc(
            ratio,
            1.0,
            &params,
            RESAMPLER_CHUNK_IN_FRAMES,
            out_spec.channels as usize,
            rubato::FixedAsync::Input,
        )
        .map_err(|e| format!("resampler init failed: {e:?}"))?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::audio::{AudioSpec, SampleFormat};

    #[test]
    fn create_optional_f32_resampler_none_when_same_rate() {
        let spec = AudioSpec {
            sample_rate_hz: 48_000,
            channels: 2,
            sample_format: SampleFormat::Float32,
        };
        assert!(create_optional_f32_resampler(spec, spec).unwrap().is_none());
    }

    #[test]
    fn create_optional_f32_resampler_some_when_rate_differs() {
        let in_spec = AudioSpec {
            sample_rate_hz: 48_000,
            channels: 2,
            sample_format: SampleFormat::Float32,
        };
        let out_spec = AudioSpec {
            sample_rate_hz: 44_100,
            channels: 2,
            sample_format: SampleFormat::Float32,
        };
        assert!(
            create_optional_f32_resampler(in_spec, out_spec)
                .unwrap()
                .is_some()
        );
    }
}
