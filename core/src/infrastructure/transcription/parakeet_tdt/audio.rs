use ndarray::Array2;
use rustfft::{num_complex::Complex, FftPlanner};

use crate::shared::kernel::error::{AppError, AppResult};

pub const SAMPLE_RATE_HZ: usize = 16_000;
pub const HOP_LENGTH: usize = 160;
pub const ENCODER_STRIDE: usize = 8;
pub const FEATURE_SIZE: usize = 128;
pub const N_FFT: usize = 512;
pub const WIN_LENGTH: usize = 400;
pub const PREEMPHASIS: f32 = 0.97;

pub fn extract_tdt_features(audio_16khz_mono_f32: &[f32]) -> AppResult<Array2<f32>> {
    if audio_16khz_mono_f32.is_empty() {
        return Err(AppError::invalid_input("empty audio chunk"));
    }

    let emphasized = apply_preemphasis(audio_16khz_mono_f32, PREEMPHASIS);
    let spectrogram = stft_power_spectrogram(&emphasized, N_FFT, HOP_LENGTH, WIN_LENGTH)?;
    let mel_filterbank = create_mel_filterbank(N_FFT, FEATURE_SIZE, SAMPLE_RATE_HZ);
    let mel_spectrogram = mel_filterbank.dot(&spectrogram);

    let log_zero_guard: f32 = 2.0f32.powi(-24);
    let mut features = mel_spectrogram
        .mapv(|x| (x + log_zero_guard).ln())
        .t()
        .to_owned();

    // Normalize per feature: mean=0, std=1 with Bessel's correction (N-1).
    // This matches the reference parakeet-rs preprocessor.
    let num_frames = features.shape()[0];
    let num_features = features.shape()[1];
    if num_frames > 0 && num_features > 0 {
        for feat_idx in 0..num_features {
            let mean: f32 = features.column(feat_idx).iter().sum::<f32>() / num_frames as f32;
            let variance: f32 = if num_frames > 1 {
                features
                    .column(feat_idx)
                    .iter()
                    .map(|&x| {
                        let d = x - mean;
                        d * d
                    })
                    .sum::<f32>()
                    / (num_frames as f32 - 1.0)
            } else {
                0.0
            };
            let std = variance.sqrt() + 1e-5;
            for val in features.column_mut(feat_idx).iter_mut() {
                *val = (*val - mean) / std;
            }
        }
    }

    Ok(features)
}

fn apply_preemphasis(audio: &[f32], coef: f32) -> Vec<f32> {
    if audio.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(audio.len());
    out.push(audio[0]);
    for i in 1..audio.len() {
        out.push(audio[i] - coef * audio[i - 1]);
    }
    out
}

fn stft_power_spectrogram(
    audio: &[f32],
    n_fft: usize,
    hop_length: usize,
    win_length: usize,
) -> AppResult<Array2<f32>> {
    if n_fft == 0 || hop_length == 0 || win_length == 0 {
        return Err(AppError::invalid_input("invalid STFT params"));
    }

    let pad = n_fft / 2;
    let mut padded = vec![0.0f32; pad];
    padded.extend_from_slice(audio);
    padded.resize(padded.len() + pad, 0.0);

    if padded.len() < n_fft {
        padded.resize(n_fft, 0.0);
    }

    let window = hann_window(win_length);
    let num_frames = (padded.len() - n_fft) / hop_length + 1;
    let freq_bins = n_fft / 2 + 1;
    let mut spectrogram = Array2::<f32>::zeros((freq_bins, num_frames));

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n_fft);

    for frame_idx in 0..num_frames {
        let start = frame_idx * hop_length;
        let mut frame = vec![Complex::new(0.0f32, 0.0f32); n_fft];
        // Match parakeet-rs: window starts at index 0 (no additional centering in the frame).
        let copy_len = win_length.min(padded.len().saturating_sub(start));
        for i in 0..copy_len {
            frame[i] = Complex::new(padded[start + i] * window[i], 0.0);
        }
        fft.process(&mut frame);
        for k in 0..freq_bins {
            let mag = frame[k].norm();
            spectrogram[[k, frame_idx]] = mag * mag;
        }
    }

    Ok(spectrogram)
}

fn hann_window(window_length: usize) -> Vec<f32> {
    if window_length <= 1 {
        return vec![1.0f32; window_length];
    }
    (0..window_length)
        .map(|i| {
            0.5f32
                - 0.5f32
                    * ((2.0f32 * std::f32::consts::PI * i as f32) / (window_length as f32 - 1.0))
                        .cos()
        })
        .collect()
}

const F_SP: f64 = 200.0 / 3.0;
const MIN_LOG_HZ: f64 = 1000.0;
const MIN_LOG_MEL: f64 = MIN_LOG_HZ / F_SP;
const LOG_STEP: f64 = 0.068_751_777_420_949_12;

fn hz_to_mel_slaney(hz: f64) -> f64 {
    if hz < MIN_LOG_HZ {
        hz / F_SP
    } else {
        MIN_LOG_MEL + (hz / MIN_LOG_HZ).ln() / LOG_STEP
    }
}

fn mel_to_hz_slaney(mel: f64) -> f64 {
    if mel < MIN_LOG_MEL {
        mel * F_SP
    } else {
        MIN_LOG_HZ * ((mel - MIN_LOG_MEL) * LOG_STEP).exp()
    }
}

fn create_mel_filterbank(n_fft: usize, n_mels: usize, sample_rate: usize) -> Array2<f32> {
    let freq_bins = n_fft / 2 + 1;
    let mut filterbank = Array2::<f32>::zeros((n_mels, freq_bins));
    let fmax = sample_rate as f64 / 2.0;
    let mel_min = hz_to_mel_slaney(0.0);
    let mel_max = hz_to_mel_slaney(fmax);
    let mel_points: Vec<f64> = (0..=n_mels + 1)
        .map(|i| mel_to_hz_slaney(mel_min + (mel_max - mel_min) * i as f64 / (n_mels + 1) as f64))
        .collect();
    let fft_freqs: Vec<f64> = (0..freq_bins)
        .map(|i| i as f64 * sample_rate as f64 / n_fft as f64)
        .collect();
    let fdiff: Vec<f64> = mel_points.windows(2).map(|w| w[1] - w[0]).collect();

    for i in 0..n_mels {
        for (k, &freq) in fft_freqs.iter().enumerate() {
            let lower = (freq - mel_points[i]) / fdiff[i];
            let upper = (mel_points[i + 2] - freq) / fdiff[i + 1];
            filterbank[[i, k]] = 0.0f64.max(lower.min(upper)) as f32;
        }
    }

    for i in 0..n_mels {
        let norm = 2.0 / (mel_points[i + 2] - mel_points[i]);
        for k in 0..freq_bins {
            filterbank[[i, k]] *= norm as f32;
        }
    }

    filterbank
}
