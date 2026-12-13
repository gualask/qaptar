use windows::Win32::Media::Audio::IMMDevice;

use super::format::format_capture_format;
use crate::recording::domain::MicMode;
use crate::recording::infrastructure::windows::capture::wasapi::MixFormat;
use crate::recording::infrastructure::windows::com::ComMtaGuard;
use crate::recording::infrastructure::windows::endpoints::{
    audio_client, default_microphone, device_enumerator, resolve_render_device,
};

/// The formats a recording with these settings starts from, a line of the
/// log for each device.
pub fn probe_startup_formats(mic_mode: MicMode, render_device_id: Option<&str>) -> Vec<String> {
    let _com = ComMtaGuard::try_new();
    let enumerator = match device_enumerator() {
        Ok(enumerator) => enumerator,
        Err(e) => return vec![format!("audio_probe: {e}")],
    };

    let render = resolve_render_device(&enumerator, render_device_id);
    let mut lines = vec![mix_format_line("render_mix_format", render)];
    if mic_mode != MicMode::Off {
        let microphone = default_microphone(&enumerator);
        lines.push(mix_format_line("mic_mix_format", microphone));
    }
    lines
}

fn mix_format_line(label: &str, device: Result<IMMDevice, String>) -> String {
    let format = device.and_then(|device| MixFormat::of(&audio_client(&device)?)?.capture_format());
    match format {
        Ok(format) => format!("{label}: {}", format_capture_format(format)),
        Err(e) => format!("{label}: error: {e}"),
    }
}
