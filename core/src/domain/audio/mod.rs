#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleFormat {
    Pcm16,
    Float32,
}

impl SampleFormat {
    pub fn bits_per_sample(self) -> u16 {
        match self {
            SampleFormat::Pcm16 => 16,
            SampleFormat::Float32 => 32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSpec {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub sample_format: SampleFormat,
}

impl AudioSpec {
    pub const fn new(sample_rate_hz: u32, channels: u16, sample_format: SampleFormat) -> Self {
        Self {
            sample_rate_hz,
            channels,
            sample_format,
        }
    }

    pub fn bytes_per_frame(self) -> u16 {
        let bytes_per_sample = self.bits_per_sample() / 8;
        self.channels * bytes_per_sample
    }

    pub fn bits_per_sample(self) -> u16 {
        self.sample_format.bits_per_sample()
    }

    pub fn wav_audio_format_tag(self) -> u16 {
        match self.sample_format {
            SampleFormat::Pcm16 => 0x0001,
            SampleFormat::Float32 => 0x0003,
        }
    }
}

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
