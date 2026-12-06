//! The encoder's input: the log-mel spectrogram Parakeet was trained on,
//! computed by NeMo's own preprocessor exported to ONNX.

use ndarray::{Array1, Array2, Array3};
use ort::session::{Session, builder::SessionBuilder};

use crate::shared::kernel::error::{AppError, AppResult};

pub const SAMPLE_RATE_HZ: usize = 16_000;
pub const HOP_LENGTH: usize = 160;
pub const ENCODER_STRIDE: usize = 8;

/// `nemo128.onnx` from `istupakov/parakeet-tdt-0.6b-v3-onnx` at `MODEL_COMMIT`
/// (CC-BY-4.0; SHA-256 a9fde148…019e9f): pre-emphasis, STFT, 128 mel bands,
/// log and per-band normalization, as NeMo computes them.
const PREPROCESSOR: &[u8] = include_bytes!("nemo128.onnx");

/// The preprocessor pads the audio by reflecting 256 samples, half its STFT
/// window, at each end: it refuses a chunk of 256 samples or fewer.
const MIN_SAMPLES: usize = 257;

pub(crate) fn load_preprocessor(builder: &SessionBuilder) -> AppResult<Session> {
    builder
        .clone()
        .commit_from_memory(PREPROCESSOR)
        .map_err(|e| AppError::infrastructure("parakeet tdt load preprocessor", e.to_string()))
}

/// The features of a chunk, shaped `[1, 128, frames]` as the encoder takes
/// them.
pub(crate) struct Features {
    pub values: Array3<f32>,
    /// The frames that hold audio; the rest are padding.
    pub len: i64,
}

pub(crate) fn extract_features(preprocessor: &mut Session, audio: &[f32]) -> AppResult<Features> {
    if audio.is_empty() {
        return Err(AppError::invalid_input("empty audio chunk"));
    }
    let mut padded = audio.to_vec();
    padded.resize(audio.len().max(MIN_SAMPLES), 0.0);
    let samples = padded.len();
    let waveforms = Array2::from_shape_vec((1, samples), padded)
        .map_err(|e| AppError::infrastructure("parakeet tdt preprocessor input", e.to_string()))?;
    let lens = Array1::from_vec(vec![samples as i64]);

    let outputs = preprocessor
        .run(ort::inputs!(
            "waveforms" => ort::value::Value::from_array(waveforms).map_err(ort_error("parakeet tdt preprocessor input"))?,
            "waveforms_lens" => ort::value::Value::from_array(lens).map_err(ort_error("parakeet tdt preprocessor length"))?,
        ))
        .map_err(ort_error("parakeet tdt preprocessor run"))?;

    let (shape, data) = outputs["features"]
        .try_extract_tensor::<f32>()
        .map_err(ort_error("parakeet tdt preprocessor extract features"))?;
    let (_, lens) = outputs["features_lens"]
        .try_extract_tensor::<i64>()
        .map_err(ort_error("parakeet tdt preprocessor extract lengths"))?;
    let dims = shape.as_ref();
    let &[batch, bands, frames] = dims else {
        return Err(AppError::infrastructure(
            "parakeet tdt preprocessor output",
            format!("expected 3D tensor, got {dims:?}"),
        ));
    };
    let values = Array3::from_shape_vec(
        (batch as usize, bands as usize, frames as usize),
        data.to_vec(),
    )
    .map_err(|e| AppError::infrastructure("parakeet tdt preprocessor output", e.to_string()))?;
    let len = lens.first().copied().ok_or_else(|| {
        AppError::infrastructure("parakeet tdt preprocessor output", "lengths are empty")
    })?;
    Ok(Features { values, len })
}

fn ort_error(op: &'static str) -> impl Fn(ort::Error) -> AppError {
    move |e| AppError::infrastructure(op, e.to_string())
}

#[cfg(test)]
mod tests {
    use ndarray::Axis;

    use super::*;
    use crate::transcription::infrastructure::ort::ort_session::create_cpu_session_builder;

    fn preprocessor() -> Session {
        load_preprocessor(&create_cpu_session_builder().unwrap()).unwrap()
    }

    /// A 440 Hz tone over a little deterministic noise.
    fn speechless(samples: usize) -> Vec<f32> {
        let mut seed = 1u32;
        (0..samples)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = (seed >> 8) as f32 / (1 << 24) as f32 - 0.5;
                let t = i as f32 / SAMPLE_RATE_HZ as f32;
                0.3 * (2. * std::f32::consts::PI * 440. * t).sin() + 0.01 * noise
            })
            .collect()
    }

    #[test]
    fn a_second_of_audio_gives_a_frame_per_hop_in_128_normalized_bands() {
        let features = extract_features(&mut preprocessor(), &speechless(16_000)).unwrap();

        assert_eq!(features.values.shape(), &[1, 128, 101]);
        assert_eq!(features.len, 101);
        for band in features.values.index_axis(Axis(0), 0).axis_iter(Axis(0)) {
            let mean = band.mean().unwrap();
            let std = band.std(1.);
            assert!(mean.abs() < 1e-3, "band mean {mean}");
            assert!((std - 1.).abs() < 1e-2, "band std {std}");
        }
    }

    #[test]
    fn a_chunk_shorter_than_the_window_is_padded_with_silence() {
        let features = extract_features(&mut preprocessor(), &speechless(100)).unwrap();

        assert_eq!(features.values.shape(), &[1, 128, 2]);
        assert_eq!(features.len, 2);
        assert!(features.values.iter().all(|value| value.is_finite()));
    }

    #[test]
    fn an_empty_chunk_is_refused() {
        assert!(extract_features(&mut preprocessor(), &[]).is_err());
    }
}
