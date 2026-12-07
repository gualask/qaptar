use crate::shared::audio::AudioSpec;

use super::super::super::format::CaptureFormat;
use super::super::client_init::initialize_in_mix_format;
use super::super::event_handle::AutoResetEvent;
use crate::recording::infrastructure::windows::endpoints::{default_microphone, device_enumerator};
use crate::shared::audio::dsp::FrameConverter;

pub(super) struct MicInputChain {
    pub(super) client: windows::Win32::Media::Audio::IAudioClient,
    pub(super) capture: windows::Win32::Media::Audio::IAudioCaptureClient,
    pub(super) in_spec: CaptureFormat,
    /// From the microphone's format to the render stream's; `None` when
    /// they already match.
    pub(super) converter: Option<FrameConverter>,
    pub(super) event: AutoResetEvent,
}

pub(super) fn create(master_spec: &AudioSpec) -> Result<MicInputChain, String> {
    use windows::Win32::Media::Audio::{IAudioCaptureClient, IAudioClient};
    use windows::Win32::System::Com::CLSCTX_ALL;

    let device = default_microphone(&device_enumerator()?)?;
    let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }
        .map_err(|e| format!("Activate(IAudioClient) failed: {e:?}"))?;

    let in_spec = initialize_in_mix_format(&client, false)?;
    let mic_spec = AudioSpec {
        sample_rate_hz: in_spec.sample_rate_hz,
        channels: in_spec.channels,
        sample_format: master_spec.sample_format,
    };
    let converter = if mic_spec == *master_spec {
        None
    } else {
        Some(FrameConverter::create(mic_spec, *master_spec)?)
    };
    let capture: IAudioCaptureClient = unsafe { client.GetService() }
        .map_err(|e| format!("mic IAudioClient.GetService(IAudioCaptureClient) failed: {e:?}"))?;

    let event = AutoResetEvent::create()?;
    unsafe { client.SetEventHandle(event.raw()) }
        .map_err(|e| format!("mic IAudioClient.SetEventHandle failed: {e:?}"))?;

    Ok(MicInputChain {
        client,
        capture,
        in_spec,
        converter,
        event,
    })
}
