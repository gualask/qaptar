use crate::recording::infrastructure::windows::capture::wasapi::{
    CaptureFormat, CaptureSampleFormat,
};

pub(crate) fn format_capture_format(f: CaptureFormat) -> String {
    let base = format!("{}ch {}Hz", f.channels, f.sample_rate_hz);
    let valid = f.valid_bits_per_sample;
    match f.sample_format {
        CaptureSampleFormat::Float32 => format!("{base} float32"),
        CaptureSampleFormat::Pcm16 => format!("{base} pcm16"),
        CaptureSampleFormat::Pcm24 => format!("{base} pcm24 (valid {valid} bits)"),
        CaptureSampleFormat::Pcm32 => format!("{base} pcm32 (valid {valid} bits)"),
    }
}
