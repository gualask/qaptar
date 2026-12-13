use windows::Win32::Media::Audio::{
    IAudioClient, WAVE_FORMAT_PCM, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::Media::KernelStreaming::{KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE};
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::CoTaskMemFree;

#[derive(Debug, Clone, Copy)]
pub(crate) enum CaptureSampleFormat {
    Float32,
    Pcm16,
    Pcm24,
    Pcm32,
}

impl CaptureSampleFormat {
    /// Signed integer samples in containers of `bits`.
    fn pcm(bits: u16) -> Result<Self, String> {
        match bits {
            16 => Ok(Self::Pcm16),
            24 => Ok(Self::Pcm24),
            32 => Ok(Self::Pcm32),
            _ => Err(format!("unsupported pcm container: {bits} bits")),
        }
    }

    fn float(bits: u16) -> Result<Self, String> {
        match bits {
            32 => Ok(Self::Float32),
            _ => Err(format!("unsupported float format: {bits} bits")),
        }
    }

    /// The bytes each sample takes in a packet.
    pub(crate) fn byte_width(self) -> usize {
        match self {
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
            Self::Float32 | Self::Pcm32 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CaptureFormat {
    pub(crate) sample_rate_hz: u32,
    pub(crate) channels: u16,
    pub(crate) sample_format: CaptureSampleFormat,
    pub(crate) valid_bits_per_sample: u16,
}

/// An endpoint's mix format, which WASAPI allocates and this frees.
pub(crate) struct MixFormat(*mut WAVEFORMATEX);

impl MixFormat {
    pub(crate) fn of(client: &IAudioClient) -> Result<Self, String> {
        let ptr =
            unsafe { client.GetMixFormat() }.map_err(|e| format!("GetMixFormat failed: {e:?}"))?;
        if ptr.is_null() {
            return Err("GetMixFormat returned null".to_string());
        }
        Ok(Self(ptr))
    }

    pub(crate) fn as_ptr(&self) -> *const WAVEFORMATEX {
        self.0
    }

    /// The format, if the recording can read its samples.
    pub(crate) fn capture_format(&self) -> Result<CaptureFormat, String> {
        // SAFETY: WASAPI allocated the format, and it lives until `self` drops.
        unsafe { parse_waveformatex_to_capture_format(self.0) }
    }
}

impl Drop for MixFormat {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) };
    }
}

/// # Safety
///
/// `ptr` is a mix format that WASAPI allocated: at least a `WAVEFORMATEX`, and
/// a `WAVEFORMATEXTENSIBLE` when its tag and extension size say so.
unsafe fn parse_waveformatex_to_capture_format(
    ptr: *const WAVEFORMATEX,
) -> Result<CaptureFormat, String> {
    // SAFETY: the caller passes at least a `WAVEFORMATEX`.
    let fmt: WAVEFORMATEX = unsafe { std::ptr::read_unaligned(ptr) };
    check_layout(&fmt)?;
    let bits = fmt.wBitsPerSample;
    let format_tag = fmt.wFormatTag;
    let (sample_format, valid_bits_per_sample) = match u32::from(format_tag) {
        WAVE_FORMAT_IEEE_FLOAT => (CaptureSampleFormat::float(bits)?, bits),
        WAVE_FORMAT_PCM => (CaptureSampleFormat::pcm(bits)?, bits),
        WAVE_FORMAT_EXTENSIBLE => {
            let extra = size_of::<WAVEFORMATEXTENSIBLE>() - size_of::<WAVEFORMATEX>();
            if usize::from(fmt.cbSize) < extra {
                return Err("truncated extensible mix format".into());
            }
            // SAFETY: the tag and extension size describe a full WAVEFORMATEXTENSIBLE.
            let ext = unsafe { std::ptr::read_unaligned(ptr.cast::<WAVEFORMATEXTENSIBLE>()) };
            extensible_sample_format(&ext, bits)?
        }
        _ => return Err(format!("unsupported mix format tag: {format_tag}")),
    };

    Ok(CaptureFormat {
        sample_rate_hz: fmt.nSamplesPerSec,
        channels: fmt.nChannels,
        sample_format,
        valid_bits_per_sample,
    })
}

/// The packet reader slices raw packets by channels and container width: they
/// must add up to the frames the device writes.
fn check_layout(fmt: &WAVEFORMATEX) -> Result<(), String> {
    let channels = fmt.nChannels;
    let bits = fmt.wBitsPerSample;
    if channels == 0 {
        return Err("invalid channel count in mix format".to_string());
    }
    if fmt.nSamplesPerSec == 0
        || !bits.is_multiple_of(8)
        || channels.checked_mul(bits / 8) != Some(fmt.nBlockAlign)
    {
        return Err("invalid sample rate or block alignment in mix format".into());
    }
    Ok(())
}

/// The samples of an extensible format in containers of `bits`, and how many
/// of those bits carry the signal.
fn extensible_sample_format(
    ext: &WAVEFORMATEXTENSIBLE,
    bits: u16,
) -> Result<(CaptureSampleFormat, u16), String> {
    let subtype = ext.SubFormat;
    if subtype == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT {
        return Ok((CaptureSampleFormat::float(bits)?, bits));
    }
    if subtype != KSDATAFORMAT_SUBTYPE_PCM {
        return Err("unsupported WAVE_FORMAT_EXTENSIBLE subtype".to_string());
    }
    // SAFETY: every member of the union is a `u16`.
    let valid_bits = match unsafe { ext.Samples.wValidBitsPerSample } {
        0 => bits,
        valid_bits => valid_bits,
    };
    // Valid PCM bits are left aligned, so decode the entire signed container
    // at its own scale, including the low zero bits.
    if valid_bits > bits {
        return Err("PCM precision exceeds container width".into());
    }
    Ok((CaptureSampleFormat::pcm(bits)?, valid_bits))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Media::Audio::WAVEFORMATEXTENSIBLE_0;

    fn pcm(bits: u16, valid: u16) -> WAVEFORMATEXTENSIBLE {
        WAVEFORMATEXTENSIBLE {
            Format: WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16,
                nChannels: 2,
                nSamplesPerSec: 48000,
                nBlockAlign: 2 * (bits / 8),
                wBitsPerSample: bits,
                cbSize: (size_of::<WAVEFORMATEXTENSIBLE>() - size_of::<WAVEFORMATEX>()) as u16,
                ..Default::default()
            },
            Samples: WAVEFORMATEXTENSIBLE_0 {
                wValidBitsPerSample: valid,
            },
            SubFormat: KSDATAFORMAT_SUBTYPE_PCM,
            ..Default::default()
        }
    }

    fn parse(ext: &WAVEFORMATEXTENSIBLE) -> Result<CaptureFormat, String> {
        // SAFETY: the complete extended format lives through the call.
        unsafe { parse_waveformatex_to_capture_format(&raw const ext.Format) }
    }

    #[test]
    fn pcm_stride_follows_the_container() {
        for valid in [16, 24, 32] {
            let format = parse(&pcm(32, valid)).unwrap();
            assert!(matches!(format.sample_format, CaptureSampleFormat::Pcm32));
            assert_eq!(format.valid_bits_per_sample, valid);
        }
        assert!(matches!(
            parse(&pcm(24, 24)).unwrap().sample_format,
            CaptureSampleFormat::Pcm24
        ));
    }

    #[test]
    fn float_samples_are_32_bits_wide() {
        let mut ext = pcm(32, 32);
        ext.SubFormat = KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
        assert!(matches!(
            parse(&ext).unwrap().sample_format,
            CaptureSampleFormat::Float32
        ));
        let mut ext = pcm(16, 16);
        ext.SubFormat = KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
        assert!(parse(&ext).is_err());
        let mut plain = pcm(16, 0);
        plain.Format.wFormatTag = WAVE_FORMAT_PCM as u16;
        plain.Format.cbSize = 0;
        assert!(matches!(
            parse(&plain).unwrap().sample_format,
            CaptureSampleFormat::Pcm16
        ));
    }

    #[test]
    fn rejects_inconsistent_packet_layouts() {
        assert!(parse(&pcm(16, 24)).is_err());
        let mut ext = pcm(32, 24);
        ext.Format.nBlockAlign = 6;
        assert!(parse(&ext).is_err());
        let mut ext = pcm(32, 24);
        ext.Format.cbSize = 0;
        assert!(parse(&ext).is_err());
    }
}
