#[cfg(windows)]
use windows::Win32::Media::Audio::WAVEFORMATEX;

#[cfg(windows)]
#[derive(Debug, Clone, Copy)]
pub(crate) enum CaptureSampleFormat {
    Float32,
    Pcm16,
    Pcm24,
    Pcm32,
}

#[cfg(windows)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct CaptureFormat {
    pub(crate) sample_rate_hz: u32,
    pub(crate) channels: u16,
    pub(crate) sample_format: CaptureSampleFormat,
    pub(crate) bytes_per_sample: u16,
    pub(crate) valid_bits_per_sample: u16,
}

#[cfg(windows)]
pub(crate) unsafe fn parse_waveformatex_to_capture_format(
    ptr: *const WAVEFORMATEX,
) -> Result<CaptureFormat, String> {
    use windows::Win32::Media::Audio::WAVEFORMATEXTENSIBLE;
    use windows::Win32::Media::KernelStreaming::KSDATAFORMAT_SUBTYPE_PCM;
    use windows::core::GUID;

    const WAVE_FORMAT_PCM: u16 = 0x0001;
    const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
    const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

    const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: GUID =
        GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);

    // SAFETY: the caller passes a mix format that WASAPI allocated, at least
    // a `WAVEFORMATEX`, and a `WAVEFORMATEXTENSIBLE` when the tag says so.
    let fmt: WAVEFORMATEX = unsafe { std::ptr::read_unaligned(ptr) };
    let channels = fmt.nChannels;
    if channels == 0 {
        return Err("invalid channel count in mix format".to_string());
    }
    let sample_rate_hz = fmt.nSamplesPerSec;
    let bits_per_sample = fmt.wBitsPerSample;
    let format_tag = fmt.wFormatTag;
    let bytes_per_sample = (fmt.nBlockAlign / channels).max(1);

    let (sample_format, valid_bits_per_sample) = match format_tag {
        t if t == WAVE_FORMAT_IEEE_FLOAT => {
            if bits_per_sample != 32 {
                return Err(format!("unsupported float format: {bits_per_sample} bits"));
            }
            (CaptureSampleFormat::Float32, 32)
        }
        t if t == WAVE_FORMAT_PCM => match bits_per_sample {
            16 => (CaptureSampleFormat::Pcm16, 16),
            24 => (CaptureSampleFormat::Pcm24, 24),
            32 => (CaptureSampleFormat::Pcm32, 32),
            _ => return Err(format!("unsupported pcm format: {bits_per_sample} bits")),
        },
        t if t == WAVE_FORMAT_EXTENSIBLE => {
            // SAFETY: the tag says the format is a `WAVEFORMATEXTENSIBLE`.
            let ext: WAVEFORMATEXTENSIBLE =
                unsafe { std::ptr::read_unaligned(ptr.cast::<WAVEFORMATEXTENSIBLE>()) };
            let ext_format: WAVEFORMATEX = ext.Format;
            let ext_bits_per_sample = ext_format.wBitsPerSample;
            let valid_bits = unsafe { ext.Samples.wValidBitsPerSample };
            let valid_bits = if valid_bits == 0 {
                ext_bits_per_sample
            } else {
                valid_bits
            };

            let sub = ext.SubFormat;
            if sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT {
                if ext_bits_per_sample != 32 {
                    return Err(format!(
                        "unsupported extensible float format: {ext_bits_per_sample} bits"
                    ));
                }
                (CaptureSampleFormat::Float32, 32)
            } else if sub == KSDATAFORMAT_SUBTYPE_PCM {
                match valid_bits {
                    16 => (CaptureSampleFormat::Pcm16, 16),
                    24 => (CaptureSampleFormat::Pcm24, 24),
                    32 => (CaptureSampleFormat::Pcm32, 32),
                    _ => {
                        return Err(format!(
                            "unsupported extensible pcm: valid_bits={valid_bits} container_bits={ext_bits_per_sample}"
                        ));
                    }
                }
            } else {
                return Err("unsupported WAVE_FORMAT_EXTENSIBLE subtype".to_string());
            }
        }
        _ => return Err(format!("unsupported mix format tag: {format_tag}")),
    };

    if matches!(sample_format, CaptureSampleFormat::Pcm24)
        && !(bytes_per_sample == 3 || bytes_per_sample == 4)
    {
        return Err(format!(
            "unsupported PCM24 container: {bytes_per_sample} bytes/sample"
        ));
    }

    Ok(CaptureFormat {
        sample_rate_hz,
        channels,
        sample_format,
        bytes_per_sample,
        valid_bits_per_sample,
    })
}
