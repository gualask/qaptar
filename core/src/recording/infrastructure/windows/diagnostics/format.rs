use crate::recording::infrastructure::windows::capture::wasapi::{
    CaptureFormat, CaptureSampleFormat,
};

pub(crate) fn format_capture_format(f: CaptureFormat) -> String {
    let base = format!("{}ch {}Hz", f.channels, f.sample_rate_hz);
    match f.sample_format {
        CaptureSampleFormat::Float32 => format!("{base} float32"),
        CaptureSampleFormat::Pcm16 => format!("{base} pcm16"),
        CaptureSampleFormat::Pcm32 => {
            let c = f.bytes_per_sample as u32 * 8;
            format!(
                "{base} pcm32 (container {c} bits, valid {} bits)",
                f.valid_bits_per_sample
            )
        }
        CaptureSampleFormat::Pcm24 => {
            let c = f.bytes_per_sample as u32 * 8;
            format!(
                "{base} pcm24 (container {c} bits, valid {} bits)",
                f.valid_bits_per_sample
            )
        }
    }
}
