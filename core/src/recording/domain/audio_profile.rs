use crate::recording::domain::CaptureMode;
use crate::shared::audio::{AudioSpec, SampleFormat};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioProfile {
    Speech,
    Standard,
    Studio,
}

impl AudioProfile {
    pub const fn as_str(self) -> &'static str {
        match self {
            AudioProfile::Speech => "speech",
            AudioProfile::Standard => "standard",
            AudioProfile::Studio => "studio",
        }
    }

    pub fn spec(self) -> AudioSpec {
        match self {
            AudioProfile::Speech => AudioSpec::new(16_000, 1, SampleFormat::Pcm16),
            AudioProfile::Standard => AudioSpec::new(48_000, 2, SampleFormat::Pcm16),
            AudioProfile::Studio => AudioSpec::new(48_000, 2, SampleFormat::Float32),
        }
    }
}

impl std::str::FromStr for AudioProfile {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "speech" => Ok(AudioProfile::Speech),
            "standard" => Ok(AudioProfile::Standard),
            "studio" => Ok(AudioProfile::Studio),
            _ => Err("invalid profile (use: speech|standard|studio)".to_string()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MicMode {
    #[default]
    Off,
    On,
    Auto,
}

impl MicMode {
    /// The microphone mode a capture runs with. In system mix, Auto has always
    /// behaved as On; capturing one app, Auto gates the microphone on whether
    /// that app is using it (Windows).
    pub fn effective_for(self, mode: &CaptureMode) -> MicMode {
        match (self, mode) {
            (MicMode::Auto, CaptureMode::SystemMix) => MicMode::On,
            (mic_mode, _) => mic_mode,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            MicMode::Off => "off",
            MicMode::On => "on",
            MicMode::Auto => "auto",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_microphone_is_on_in_system_mix_and_gated_for_one_app() {
        let app = CaptureMode::App { selected_app: None };
        assert_eq!(
            MicMode::Auto.effective_for(&CaptureMode::SystemMix),
            MicMode::On
        );
        assert_eq!(MicMode::Auto.effective_for(&app), MicMode::Auto);
        assert_eq!(
            MicMode::Off.effective_for(&CaptureMode::SystemMix),
            MicMode::Off
        );
        assert_eq!(MicMode::On.effective_for(&app), MicMode::On);
    }
}
