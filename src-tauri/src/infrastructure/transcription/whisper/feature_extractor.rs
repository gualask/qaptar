use ndarray::{Array1, Array2, Array3, Axis};
use rustfft::num_complex::Complex;
use rustfft::FftPlanner;

use crate::shared::error::{AppError, AppResult};

const SAMPLE_RATE_HZ: usize = 16_000;
const N_FFT: usize = 400;
const HOP_LENGTH: usize = 160;
const CHUNK_LENGTH_S: usize = 30;
const N_SAMPLES: usize = CHUNK_LENGTH_S * SAMPLE_RATE_HZ; // 480000
const N_FRAMES: usize = N_SAMPLES / HOP_LENGTH; // 3000

pub struct WhisperFeatureExtractor {
    mel_filters: Array2<f32>, // [n_mels, n_fft/2+1]
    window: Array1<f32>,      // [n_fft]
}

impl WhisperFeatureExtractor {
    pub fn new(num_mel_bins: usize) -> AppResult<Self> {
        if num_mel_bins == 0 {
            return Err(AppError::invalid_input("num_mel_bins must be > 0"));
        }
        let mel_filters = build_mel_filterbank(num_mel_bins, SAMPLE_RATE_HZ as f32, N_FFT)?;
        let window = hann_window(N_FFT);
        Ok(Self {
            mel_filters,
            window,
        })
    }

    pub fn extract(&self, audio_16khz_mono_f32: &[f32]) -> Array3<f32> {
        let mut pcm = audio_16khz_mono_f32.to_vec();
        if pcm.len() < N_SAMPLES {
            pcm.resize(N_SAMPLES, 0.0);
        } else {
            pcm.truncate(N_SAMPLES);
        }

        let stft = self.stft_power(&pcm);
        let mel = self.mel_filters.dot(&stft);
        let log_mel = log_mel_spectrogram(&mel);
        log_mel.insert_axis(Axis(0))
    }

    fn stft_power(&self, pcm: &[f32]) -> Array2<f32> {
        let padded = pad_reflect(pcm, N_FFT / 2);
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(N_FFT);

        let mut out = Array2::<f32>::zeros((N_FFT / 2 + 1, N_FRAMES));
        let mut frame_idx = 0usize;
        let mut start = 0usize;

        while start + N_FFT <= padded.len() && frame_idx < N_FRAMES {
            let frame = &padded[start..start + N_FFT];

            let mut buffer: Vec<Complex<f32>> = frame
                .iter()
                .zip(self.window.iter())
                .map(|(&x, &w)| Complex { re: x * w, im: 0.0 })
                .collect();

            fft.process(&mut buffer);

            for k in 0..=(N_FFT / 2) {
                out[[k, frame_idx]] = buffer[k].norm_sqr();
            }

            frame_idx += 1;
            start += HOP_LENGTH;
        }

        out
    }
}

fn hann_window(n: usize) -> Array1<f32> {
    Array1::from_shape_fn(n, |i| {
        0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos())
    })
}

fn pad_reflect(x: &[f32], pad: usize) -> Vec<f32> {
    if pad == 0 {
        return x.to_vec();
    }
    let n = x.len();
    if n == 0 {
        return vec![0.0; pad * 2];
    }

    let mut out = Vec::with_capacity(n + 2 * pad);

    // Reflect left: [x[pad] ... x[1]]
    for i in 0..pad {
        let src = (pad - i).min(n - 1);
        out.push(x[src]);
    }

    out.extend_from_slice(x);

    // Reflect right: [x[n-2] ...]
    for i in 0..pad {
        let src = n.saturating_sub(2 + i).min(n - 1);
        out.push(x[src]);
    }

    out
}

fn log_mel_spectrogram(mel_spec: &Array2<f32>) -> Array2<f32> {
    let mut log_spec = mel_spec.mapv(|x| x.max(1e-10).log10());
    let max = log_spec.fold(f32::NEG_INFINITY, |acc, &v| acc.max(v));
    log_spec.mapv_inplace(|x| x.max(max - 8.0));
    log_spec.mapv_inplace(|x| (x + 4.0) / 4.0);
    log_spec
}

fn build_mel_filterbank(
    n_mels: usize,
    sample_rate_hz: f32,
    n_fft: usize,
) -> AppResult<Array2<f32>> {
    let n_freqs = n_fft / 2 + 1;
    let f_min = 0.0;
    let f_max = sample_rate_hz / 2.0;

    let mel_min = hz_to_mel(f_min);
    let mel_max = hz_to_mel(f_max);

    let mut mel_points = Vec::with_capacity(n_mels + 2);
    for i in 0..(n_mels + 2) {
        let t = i as f32 / (n_mels + 1) as f32;
        mel_points.push(mel_min + t * (mel_max - mel_min));
    }
    let hz_points: Vec<f32> = mel_points.into_iter().map(mel_to_hz).collect();

    let fft_freqs: Vec<f32> = (0..n_freqs)
        .map(|k| k as f32 * sample_rate_hz / n_fft as f32)
        .collect();

    let mut weights = Array2::<f32>::zeros((n_mels, n_freqs));
    for m in 0..n_mels {
        let f_left = hz_points[m];
        let f_center = hz_points[m + 1];
        let f_right = hz_points[m + 2];

        if !(f_left < f_center && f_center < f_right) {
            continue;
        }

        for (k, &f) in fft_freqs.iter().enumerate() {
            let w = if f >= f_left && f <= f_center {
                (f - f_left) / (f_center - f_left)
            } else if f >= f_center && f <= f_right {
                (f_right - f) / (f_right - f_center)
            } else {
                0.0
            };
            weights[[m, k]] = w.max(0.0);
        }

        // Slaney-style normalization (used by librosa's default mel filterbank):
        // scale each filter by the width of the mel band.
        let enorm = 2.0 / (f_right - f_left);
        for k in 0..n_freqs {
            weights[[m, k]] *= enorm;
        }
    }

    Ok(weights)
}

// librosa-style (Slaney) mel scale conversions
fn hz_to_mel(hz: f32) -> f32 {
    let f_sp = 200.0 / 3.0;
    let min_log_hz = 1000.0;
    let min_log_mel = min_log_hz / f_sp;
    let logstep = (6.4_f32).ln() / 27.0;

    if hz < min_log_hz {
        hz / f_sp
    } else {
        min_log_mel + (hz / min_log_hz).ln() / logstep
    }
}

fn mel_to_hz(mel: f32) -> f32 {
    let f_sp = 200.0 / 3.0;
    let min_log_hz = 1000.0;
    let min_log_mel = min_log_hz / f_sp;
    let logstep = (6.4_f32).ln() / 27.0;

    if mel < min_log_mel {
        mel * f_sp
    } else {
        min_log_hz * ((mel - min_log_mel) * logstep).exp()
    }
}
