pub mod dsp;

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
