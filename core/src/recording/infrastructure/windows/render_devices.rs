#[cfg(not(windows))]
pub fn list_render_devices() -> Result<Vec<(String, String, bool, bool)>, String> {
    Ok(Vec::new())
}

#[cfg(windows)]
pub fn list_render_devices() -> Result<Vec<(String, String, bool, bool)>, String> {
    let _com = crate::recording::infrastructure::windows::com::ComMtaGuard::new()?;

    unsafe { list_render_devices_inner() }
}

#[cfg(windows)]
pub fn resolve_render_device(
    enumerator: &windows::Win32::Media::Audio::IMMDeviceEnumerator,
    render_device_id: Option<&str>,
) -> Result<windows::Win32::Media::Audio::IMMDevice, String> {
    use windows::Win32::Media::Audio::{eCommunications, eConsole, eRender};
    use windows::core::PCWSTR;

    match render_device_id {
        None => unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
            .map_err(|e| format!("GetDefaultAudioEndpoint(eRender,eConsole) failed: {e:?}")),
        Some(id) if id.trim().is_empty() => {
            unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
                .map_err(|e| format!("GetDefaultAudioEndpoint(eRender,eConsole) failed: {e:?}"))
        }
        Some("communications") => unsafe {
            enumerator.GetDefaultAudioEndpoint(eRender, eCommunications)
        }
        .map_err(|e| format!("GetDefaultAudioEndpoint(eRender,eCommunications) failed: {e:?}")),
        Some(id) => {
            let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr())) }
                .map_err(|e| format!("GetDevice({id}) failed: {e:?}"))
        }
    }
}

#[cfg(windows)]
unsafe fn list_render_devices_inner() -> Result<Vec<(String, String, bool, bool)>, String> {
    unsafe {
        use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
        use windows::Win32::Media::Audio::{
            DEVICE_STATE_ACTIVE, IMMDeviceEnumerator, MMDeviceEnumerator, eCommunications,
            eConsole, eRender,
        };
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::System::Com::StructuredStorage::{
            PropVariantClear, PropVariantToStringAlloc,
        };
        use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ};
        use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

        fn pwstr_to_string_and_free(p: windows::core::PWSTR) -> Option<String> {
            if p.0.is_null() {
                return None;
            }
            let s = unsafe { p.to_string() }.ok();
            unsafe { CoTaskMemFree(Some(p.0.cast())) };
            s
        }

        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("CoCreateInstance(MMDeviceEnumerator) failed: {e:?}"))?;

        let default_console = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .ok()
            .and_then(|d| d.GetId().ok())
            .and_then(pwstr_to_string_and_free);

        let default_comms = enumerator
            .GetDefaultAudioEndpoint(eRender, eCommunications)
            .ok()
            .and_then(|d| d.GetId().ok())
            .and_then(pwstr_to_string_and_free);

        let collection = enumerator
            .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
            .map_err(|e| format!("EnumAudioEndpoints failed: {e:?}"))?;

        let count = collection
            .GetCount()
            .map_err(|e| format!("IMMDeviceCollection::GetCount failed: {e:?}"))?;

        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let device = match collection.Item(i) {
                Ok(d) => d,
                Err(_) => continue,
            };

            let id = match device.GetId().ok().and_then(pwstr_to_string_and_free) {
                Some(s) => s,
                None => continue,
            };

            let store: IPropertyStore = match device.OpenPropertyStore(STGM_READ) {
                Ok(s) => s,
                Err(_) => continue,
            };

            let name = match store.GetValue(&PKEY_Device_FriendlyName) {
                Ok(mut pv) => {
                    let value = PropVariantToStringAlloc(&pv)
                        .ok()
                        .and_then(pwstr_to_string_and_free)
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| id.clone());
                    let _ = PropVariantClear(&mut pv);
                    value
                }
                Err(_) => id.clone(),
            };

            let is_default = default_console.as_deref() == Some(id.as_str());
            let is_default_communications = default_comms.as_deref() == Some(id.as_str());
            out.push((id, name, is_default, is_default_communications));
        }

        out.sort_by_key(|a| a.1.to_lowercase());
        Ok(out)
    }
}
