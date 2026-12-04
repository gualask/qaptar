use windows::Win32::Media::Audio::WAVEFORMATEX;

const COMPONENT: &str = "wasapi";

pub(crate) struct CoTaskMemWavFormat {
    pub(crate) ptr: *mut WAVEFORMATEX,
}

impl Drop for CoTaskMemWavFormat {
    fn drop(&mut self) {
        unsafe {
            windows::Win32::System::Com::CoTaskMemFree(Some(self.ptr.cast::<core::ffi::c_void>()))
        };
    }
}

pub(crate) fn get_mix_format_ptr(
    client: &windows::Win32::Media::Audio::IAudioClient,
) -> Result<CoTaskMemWavFormat, String> {
    use windows::Win32::Foundation::E_POINTER;

    let ptr: *mut WAVEFORMATEX =
        unsafe { client.GetMixFormat() }.map_err(|e| format!("GetMixFormat failed: {e:?}"))?;
    if ptr.is_null() {
        return Err(format!("GetMixFormat returned null ({E_POINTER:?})"));
    }

    Ok(CoTaskMemWavFormat { ptr })
}

pub(crate) fn initialize_shared_client(
    client: &windows::Win32::Media::Audio::IAudioClient,
    fmt_ptr: *mut WAVEFORMATEX,
    loopback: bool,
    event_callback: bool,
) -> Result<(), String> {
    use windows::Win32::Media::Audio::{
        AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK,
    };

    let loopback_s = loopback.to_string();
    let event_callback_s = event_callback.to_string();
    crate::shared::kernel::diagnostic::debug_log::event(
        "debug",
        COMPONENT,
        "audio_client_initialize",
        &[
            ("loopback", loopback_s.as_str()),
            ("event_callback", event_callback_s.as_str()),
        ],
    );

    let buffer_duration_100ns = if event_callback { 0 } else { 2_000_000i64 };
    let mut flags = 0u32;
    if loopback {
        flags |= AUDCLNT_STREAMFLAGS_LOOPBACK;
    }
    if event_callback {
        flags |= AUDCLNT_STREAMFLAGS_EVENTCALLBACK;
    }
    unsafe {
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                flags,
                buffer_duration_100ns,
                0,
                fmt_ptr,
                None,
            )
            .map_err(|e| format!("IAudioClient.Initialize failed: {e:?}"))?;
    }

    crate::shared::kernel::diagnostic::debug_log::event(
        "debug",
        COMPONENT,
        "audio_client_initialize_ok",
        &[],
    );
    Ok(())
}

pub(super) fn get_and_prepare_mix_format(
    client: &windows::Win32::Media::Audio::IAudioClient,
    loopback: bool,
    event_callback: bool,
) -> Result<CoTaskMemWavFormat, String> {
    let fmt = get_mix_format_ptr(client)?;
    let loopback_s = loopback.to_string();
    let event_callback_s = event_callback.to_string();
    crate::shared::kernel::diagnostic::debug_log::event(
        "debug",
        COMPONENT,
        "get_mix_format_ok",
        &[
            ("loopback", loopback_s.as_str()),
            ("event_callback", event_callback_s.as_str()),
        ],
    );
    initialize_shared_client(client, fmt.ptr, loopback, event_callback)?;
    Ok(fmt)
}
