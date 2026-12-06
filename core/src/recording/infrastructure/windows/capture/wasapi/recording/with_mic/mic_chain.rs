use crate::shared::audio::{AudioSpec, SampleFormat};

use super::super::super::format::{CaptureFormat, parse_waveformatex_to_capture_format};
use super::super::event_handle::AutoResetEvent;
use super::super::mix_format::get_and_prepare_mix_format;

pub(super) struct MicInputChain {
    pub(super) client: windows::Win32::Media::Audio::IAudioClient,
    pub(super) capture: windows::Win32::Media::Audio::IAudioCaptureClient,
    pub(super) in_spec: CaptureFormat,
    pub(super) processor: Option<crate::shared::audio::dsp::F32Processor>,
    pub(super) event: AutoResetEvent,
}

pub(super) fn create(master_spec: &AudioSpec) -> Result<MicInputChain, String> {
    use windows::Win32::Media::Audio::{
        IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture,
        eConsole,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(|e| format!("CoCreateInstance(MMDeviceEnumerator) failed: {e:?}"))?;

    let device = unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) }
        .map_err(|e| format!("GetDefaultAudioEndpoint(eCapture) failed: {e:?}"))?;
    let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }
        .map_err(|e| format!("Activate(IAudioClient) failed: {e:?}"))?;

    let mic_mix = get_and_prepare_mix_format(&client, false, true)?;
    let in_spec = unsafe { parse_waveformatex_to_capture_format(mic_mix.ptr)? };
    let capture: IAudioCaptureClient = unsafe { client.GetService() }
        .map_err(|e| format!("mic IAudioClient.GetService(IAudioCaptureClient) failed: {e:?}"))?;

    let processor = {
        let mic_f32_spec = AudioSpec {
            sample_rate_hz: in_spec.sample_rate_hz,
            channels: in_spec.channels,
            sample_format: SampleFormat::Float32,
        };
        if mic_f32_spec.sample_rate_hz == master_spec.sample_rate_hz
            && mic_f32_spec.channels == master_spec.channels
        {
            None
        } else {
            Some(crate::shared::audio::dsp::F32Processor::create(
                mic_f32_spec,
                *master_spec,
            )?)
        }
    };

    let event = AutoResetEvent::create()?;
    unsafe { client.SetEventHandle(event.raw()) }
        .map_err(|e| format!("mic IAudioClient.SetEventHandle failed: {e:?}"))?;

    Ok(MicInputChain {
        client,
        capture,
        in_spec,
        processor,
        event,
    })
}
