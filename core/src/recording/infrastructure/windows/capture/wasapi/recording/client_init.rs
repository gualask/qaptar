//! Opens WASAPI capture streams, shared and event-driven.
//!
//! A process loopback stream is opened in the format the recording wants
//! and Windows converts to it (`AUTOCONVERTPCM`), as Microsoft's
//! ApplicationLoopback sample does. An endpoint's loopback and a microphone
//! are opened in the endpoint's mix format, as Microsoft's capture and
//! loopback samples, Chromium and OBS do: Microsoft documents the
//! conversion flag for neither, and says loopback data is "in the device
//! format". The recording converts those itself.

use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioClient, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
    WAVEFORMATEXTENSIBLE_0,
};
use windows::Win32::Media::KernelStreaming::{
    KSAUDIO_SPEAKER_DIRECTOUT, KSAUDIO_SPEAKER_MONO, SPEAKER_FRONT_LEFT, SPEAKER_FRONT_RIGHT,
    WAVE_FORMAT_EXTENSIBLE,
};
use windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;

use super::super::format::{CaptureFormat, CaptureSampleFormat, MixFormat};
use crate::shared::audio::AudioSpec;

const COMPONENT: &str = "wasapi";
const FLOAT32_BYTES: u16 = 4;

/// The speakers of `channels` channels: mono and stereo have their standard
/// positions, any other count none.
fn channel_mask(channels: u16) -> u32 {
    match channels {
        1 => KSAUDIO_SPEAKER_MONO,
        2 => SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT,
        _ => KSAUDIO_SPEAKER_DIRECTOUT,
    }
}

/// Opens a process loopback `client` in 32-bit float at `spec`'s rate and
/// channels, which Windows converts to from the mix format.
pub(crate) fn initialize_process_loopback(
    client: &IAudioClient,
    spec: AudioSpec,
) -> Result<CaptureFormat, String> {
    // Float samples are wider than 16 bits, which `WAVEFORMATEX` documents
    // as the job of `WAVEFORMATEXTENSIBLE`.
    let block_align = spec.channels.saturating_mul(FLOAT32_BYTES);
    let format = WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16,
            nChannels: spec.channels,
            nSamplesPerSec: spec.sample_rate_hz,
            nAvgBytesPerSec: spec.sample_rate_hz.saturating_mul(u32::from(block_align)),
            nBlockAlign: block_align,
            wBitsPerSample: FLOAT32_BYTES * 8,
            cbSize: (size_of::<WAVEFORMATEXTENSIBLE>() - size_of::<WAVEFORMATEX>()) as u16,
        },
        Samples: WAVEFORMATEXTENSIBLE_0 {
            wValidBitsPerSample: FLOAT32_BYTES * 8,
        },
        dwChannelMask: channel_mask(spec.channels),
        SubFormat: KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
    };
    initialize(
        client,
        AUDCLNT_STREAMFLAGS_LOOPBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
        (&raw const format).cast::<WAVEFORMATEX>(),
    )?;
    Ok(CaptureFormat {
        sample_rate_hz: spec.sample_rate_hz,
        channels: spec.channels,
        sample_format: CaptureSampleFormat::Float32,
        bytes_per_sample: FLOAT32_BYTES,
        valid_bits_per_sample: FLOAT32_BYTES * 8,
    })
}

/// Opens an endpoint's `client` in its mix format, as the loopback of a
/// render endpoint or as a capture endpoint, and returns that format.
pub(crate) fn initialize_in_mix_format(
    client: &IAudioClient,
    loopback: bool,
) -> Result<CaptureFormat, String> {
    let mix = MixFormat::of(client)?;
    let format = mix.capture_format()?;
    let flags = if loopback {
        AUDCLNT_STREAMFLAGS_LOOPBACK
    } else {
        0
    };
    initialize(client, flags, mix.as_ptr())?;
    Ok(format)
}

fn initialize(
    client: &IAudioClient,
    flags: u32,
    format: *const WAVEFORMATEX,
) -> Result<(), String> {
    let flags = flags | AUDCLNT_STREAMFLAGS_EVENTCALLBACK;
    let flags_s = format!("{flags:#x}");
    crate::recording::application::DEBUG_LOG.event(
        "debug",
        COMPONENT,
        "audio_client_initialize",
        &[("stream_flags", flags_s.as_str())],
    );
    unsafe { client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 0, 0, format, None) }
        .map_err(|e| format!("IAudioClient.Initialize failed: {e:?}"))
}
