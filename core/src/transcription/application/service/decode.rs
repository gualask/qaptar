//! The WAV decoded for the engine, and what the job reports about it.

use std::path::Path;

use crate::shared::kernel::error::AppResult;
use crate::transcription::application::ports::TranscriptionPorts;
use crate::transcription::application::types::OnTranscriptionEvent;
use crate::transcription::domain::TranscriptionEvent;

use super::job_runner::SAMPLE_RATE_HZ;

#[derive(Debug, Clone, Copy)]
struct AudioStats {
    peak_abs: f32,
    rms: f32,
    mean: f32,
}

/// The WAV as mono 16 kHz samples, the form the engine transcribes.
pub(super) fn decode_wav(
    ports: &TranscriptionPorts,
    wav_path: &Path,
    on_event: Option<&OnTranscriptionEvent>,
) -> AppResult<Vec<f32>> {
    if let Some(cb) = on_event {
        cb(TranscriptionEvent::DecodingWav {
            wav_path: wav_path.to_path_buf(),
        });
    }
    crate::transcription::application::wav_decode::load_wav_as_mono_16khz_f32(
        ports.wav_source.as_ref(),
        wav_path,
    )
}

/// The decoded duration, and the audio levels when the debug log is on.
pub(super) fn report_decoded(cb: &OnTranscriptionEvent, audio: &[f32]) {
    cb(TranscriptionEvent::WavDecoded {
        duration_s: audio.len() as f32 / SAMPLE_RATE_HZ as f32,
    });
    if !crate::shared::kernel::diagnostic::debug_log::is_enabled() {
        return;
    }
    let stats = compute_audio_stats(audio);
    cb(TranscriptionEvent::AudioStats {
        peak_abs: stats.peak_abs,
        rms: stats.rms,
        mean: stats.mean,
    });
}

fn compute_audio_stats(audio: &[f32]) -> AudioStats {
    if audio.is_empty() {
        return AudioStats {
            peak_abs: 0.0,
            rms: 0.0,
            mean: 0.0,
        };
    }

    let mut peak_abs = 0.0f32;
    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    for &x in audio {
        let ax = x.abs();
        if ax > peak_abs {
            peak_abs = ax;
        }
        sum += x as f64;
        sum_sq += (x as f64) * (x as f64);
    }
    let n = audio.len() as f64;
    let mean = (sum / n) as f32;
    let rms = (sum_sq / n).sqrt() as f32;
    AudioStats {
        peak_abs,
        rms,
        mean,
    }
}
