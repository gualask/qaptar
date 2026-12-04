use ndarray::{Array1, Array2, Array3};
use ort::session::Session;

use crate::shared::kernel::error::{AppError, AppResult};

use super::types::{EncoderMeta, EncoderOutput};

pub(crate) fn run_encoder(
    session: &mut Session,
    features: Array2<f32>,
    input_length: i64,
    expected_encoder_dim: usize,
) -> AppResult<EncoderOutput> {
    let batch_size = 1usize;
    let time_steps = features.shape()[0];
    let feature_size = features.shape()[1];
    let input = features
        .t()
        .to_shape((batch_size, feature_size, time_steps))
        .map_err(|e| AppError::infrastructure("parakeet tdt encoder input reshape", e.to_string()))?
        .to_owned();
    let input_length = Array1::from_vec(vec![input_length.max(1)]);

    let outputs = session
        .run(ort::inputs!(
            "audio_signal" => ort::value::Value::from_array(input).map_err(ort_error("parakeet tdt encoder input"))?,
            "length" => ort::value::Value::from_array(input_length).map_err(ort_error("parakeet tdt encoder length"))?,
        ))
        .map_err(ort_error("parakeet tdt encoder run"))?;

    let encoder_out = outputs.get("outputs").ok_or_else(|| {
        AppError::infrastructure("parakeet tdt encoder output", "missing `outputs`")
    })?;
    let encoded_lengths = outputs.get("encoded_lengths").ok_or_else(|| {
        AppError::infrastructure("parakeet tdt encoder output", "missing `encoded_lengths`")
    })?;

    let (shape, data) = encoder_out
        .try_extract_tensor::<f32>()
        .map_err(ort_error("parakeet tdt encoder extract outputs"))?;
    let (_, lens_data) = encoded_lengths
        .try_extract_tensor::<i64>()
        .map_err(ort_error("parakeet tdt encoder extract lengths"))?;

    if lens_data.is_empty() {
        return Err(AppError::infrastructure(
            "parakeet tdt encoder output",
            "encoded lengths are empty",
        ));
    }

    let dims = shape.as_ref();
    if dims.len() != 3 {
        return Err(AppError::infrastructure(
            "parakeet tdt encoder output",
            format!("expected 3D tensor, got {dims:?}"),
        ));
    }

    let b = dims[0] as usize;
    let dim1 = dims[1] as usize;
    let dim2 = dims[2] as usize;
    let raw_out = Array3::from_shape_vec((b, dim1, dim2), data.to_vec()).map_err(|e| {
        AppError::infrastructure("parakeet tdt encoder output reshape", e.to_string())
    })?;
    let enc_len = lens_data[0];
    let _enc_len_usize = usize::try_from(enc_len).unwrap_or(0);

    // Some exports expose encoder output as [B, D, T] while others use [B, T, D].
    // Normalize to [B, T, D] so per-frame vectors are contiguous (faster decoder input prep).
    //
    // Prefer reading expected D from decoder contract (more robust than hardcoding 1024).
    let expected_encoder_dim = expected_encoder_dim.max(1);
    let (out, transposed) = if dim2 == expected_encoder_dim && dim1 != expected_encoder_dim {
        (raw_out, false)
    } else if dim1 == expected_encoder_dim && dim2 != expected_encoder_dim {
        (raw_out.permuted_axes([0, 2, 1]).to_owned(), true)
    } else {
        (raw_out, false)
    };

    Ok(EncoderOutput {
        meta: EncoderMeta {
            raw_shape: (b, dim1, dim2),
            normalized_shape: (out.shape()[0], out.shape()[1], out.shape()[2]),
            transposed,
        },
        out,
        len: enc_len,
    })
}

fn ort_error(op: &'static str) -> impl Fn(ort::Error) -> AppError {
    move |e| AppError::infrastructure(op, e.to_string())
}
