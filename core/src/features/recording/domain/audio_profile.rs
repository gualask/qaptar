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
    pub const fn as_str(self) -> &'static str {
        match self {
            MicMode::Off => "off",
            MicMode::On => "on",
            MicMode::Auto => "auto",
        }
    }
}
