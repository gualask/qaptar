use cpal::traits::{DeviceTrait, HostTrait};

use crate::features::recording::domain::{CaptureMode, MicMode};
use crate::features::recording::ports::startup_probe::StartupProbePort;

pub struct MacStartupProbePort;

impl StartupProbePort for MacStartupProbePort {
    fn probe_startup_formats(
        &self,
        _mode: &CaptureMode,
        mic_mode_effective: MicMode,
        render_device_id: Option<&str>,
    ) -> Vec<String> {
        probe_startup_formats(mic_mode_effective, render_device_id)
    }
}

fn probe_startup_formats(mic_mode: MicMode, render_device_id: Option<&str>) -> Vec<String> {
    let mut lines = Vec::new();

    if render_device_id.is_some() {
        lines.push(
            "render_device: custom device ignored on macOS (default output is tapped)".to_string(),
        );
    }

    let host = cpal::default_host();

    let output_sample_rate = match host.default_output_device() {
        Some(device) => match device.default_output_config() {
            Ok(supported) => {
                let config = supported.config();
                lines.push(format!(
                    "render_mix_format: {} Hz, {} ch, {} ({})",
                    config.sample_rate,
                    config.channels,
                    format_sample_format(supported.sample_format()),
                    device_name(&device),
                ));
                Some(config.sample_rate)
            }
            Err(e) => {
                lines.push(format!(
                    "render_mix_format: error: default_output_config failed: {e}"
                ));
                None
            }
        },
        None => {
            lines.push("render_mix_format: error: no default output device".to_string());
            None
        }
    };

    if mic_mode != MicMode::Off {
        lines.push(probe_mic_format(&host, output_sample_rate));
    }

    lines
}

fn probe_mic_format(host: &cpal::Host, output_sample_rate: Option<u32>) -> String {
    let Some(device) = host.default_input_device() else {
        return "mic_format: error: no default input device".to_string();
    };

    // Match the recording path: the mic is opened at the system output rate.
    let target_sample_rate = output_sample_rate.unwrap_or(48_000);
    match super::system_mix::choose_mic_config(&device, target_sample_rate) {
        Ok(supported) => {
            let config = supported.config();
            format!(
                "mic_format: {} Hz, {} ch, {} ({})",
                config.sample_rate,
                config.channels,
                format_sample_format(supported.sample_format()),
                device_name(&device),
            )
        }
        Err(e) => format!("mic_format: error: {e}"),
    }
}

fn device_name(device: &cpal::Device) -> String {
    device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "<unknown>".to_string())
}

fn format_sample_format(format: cpal::SampleFormat) -> String {
    format!("{format:?}").to_lowercase()
}
