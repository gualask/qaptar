#[cfg(not(windows))]
pub fn activate_process_loopback_audio_client(_pid: u32) -> Result<(), String> {
    Err("process loopback activation is only supported on Windows".to_string())
}

#[cfg(windows)]
const COMPONENT: &str = "activation";

#[cfg(windows)]
pub fn activate_process_loopback_audio_client(
    pid: u32,
) -> Result<windows::Win32::Media::Audio::IAudioClient, String> {
    activate_process_loopback_audio_client_with_timeout(pid, std::time::Duration::from_secs(5))
}

#[cfg(windows)]
pub fn activate_process_loopback_audio_client_with_timeout(
    pid: u32,
    timeout: std::time::Duration,
) -> Result<windows::Win32::Media::Audio::IAudioClient, String> {
    let _com = crate::recording::infrastructure::windows::com::ComMtaGuard::new()?;

    use std::mem::{ManuallyDrop, size_of};
    use std::sync::{Arc, Mutex, mpsc};

    use windows::Win32::Foundation::E_POINTER;
    use windows::Win32::Media::Audio::{
        AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0,
        AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS,
        ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
        IActivateAudioInterfaceCompletionHandler, IAudioClient,
        PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0, PropVariantClear,
    };
    use windows::Win32::System::Com::{BLOB, CoTaskMemAlloc, CoTaskMemFree};
    use windows::Win32::System::Variant::VT_BLOB;
    use windows::core::{HRESULT, IUnknown, Interface, implement};

    struct ActivationKeepAlive {
        propvariant: Box<PROPVARIANT>,
    }

    // SAFETY: COM calls the completion handler from a worker thread of the
    // MTA, and the activation runs in the MTA too (`ComMtaGuard`): the blob is
    // only read by COM, and the handler and the caller hand the client over
    // between MTA threads, where COM interfaces may be used from any thread.
    unsafe impl Send for ActivationKeepAlive {}
    unsafe impl Sync for ActivationKeepAlive {}

    /// The activated client, on its way from COM's worker thread to the
    /// caller; both live in the MTA (see `ActivationKeepAlive`).
    struct SendClient(IAudioClient);
    unsafe impl Send for SendClient {}

    fn build_keepalive(pid: u32) -> Result<ActivationKeepAlive, String> {
        let params = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: pid,
                    ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                },
            },
        };

        // ActivateAudioInterfaceAsync expects a PROPVARIANT containing a VT_BLOB with
        // AUDIOCLIENT_ACTIVATION_PARAMS. The BLOB buffer must be allocated with CoTaskMemAlloc,
        // because the receiver may free it via PropVariantClear / CoTaskMemFree.
        let cb = size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>();
        let buf = unsafe { CoTaskMemAlloc(cb) }.cast::<u8>();
        if buf.is_null() {
            return Err("CoTaskMemAlloc failed".to_string());
        }
        unsafe {
            std::ptr::copy_nonoverlapping((&params as *const _) as *const u8, buf, cb);
        }

        let blob = BLOB {
            cbSize: cb as u32,
            pBlobData: buf,
        };

        let pv_inner = PROPVARIANT_0_0 {
            vt: VT_BLOB,
            wReserved1: 0,
            wReserved2: 0,
            wReserved3: 0,
            Anonymous: PROPVARIANT_0_0_0 { blob },
        };

        let pv = PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: ManuallyDrop::new(pv_inner),
            },
        };

        Ok(ActivationKeepAlive {
            propvariant: Box::new(pv),
        })
    }

    #[implement(windows::Win32::Media::Audio::IActivateAudioInterfaceCompletionHandler)]
    struct CompletionHandler {
        sender: Mutex<Option<mpsc::Sender<Result<SendClient, String>>>>,
        _keepalive: Arc<ActivationKeepAlive>,
    }

    impl Drop for ActivationKeepAlive {
        fn drop(&mut self) {
            unsafe {
                // PropVariantClear should free the VT_BLOB buffer via CoTaskMemFree.
                // If it fails for any reason, try to free the blob pointer best-effort.
                if PropVariantClear(self.propvariant.as_mut()).is_err() {
                    let pv = &mut *self.propvariant;
                    let inner = &mut *pv.Anonymous.Anonymous;
                    if inner.vt == VT_BLOB {
                        let p = inner.Anonymous.blob.pBlobData;
                        if !p.is_null() {
                            CoTaskMemFree(Some(p.cast::<core::ffi::c_void>()));
                        }
                    }
                }
            }
        }
    }

    impl CompletionHandler_Impl {
        fn complete(&self, result: Result<SendClient, String>) -> windows::core::Result<()> {
            if let Some(tx) = self.sender.lock().unwrap().take() {
                let _ = tx.send(result);
            }
            Ok(())
        }
    }

    #[allow(non_snake_case)]
    impl windows::Win32::Media::Audio::IActivateAudioInterfaceCompletionHandler_Impl
        for CompletionHandler_Impl
    {
        fn ActivateCompleted(
            &self,
            activateoperation: windows::core::Ref<'_, IActivateAudioInterfaceAsyncOperation>,
        ) -> windows::core::Result<()> {
            let mut hr = HRESULT(0);
            let mut unk: Option<IUnknown> = None;
            let op = activateoperation.ok()?;
            unsafe { op.GetActivateResult(&mut hr, &mut unk) }?;

            let result = (|| {
                hr.ok()
                    .map_err(|e| format!("activate result failed: {e:?}"))?;
                let unk =
                    unk.ok_or_else(|| format!("activate returned null interface ({E_POINTER:?})"))?;
                unk.cast::<IAudioClient>()
                    .map(SendClient)
                    .map_err(|e| format!("cast to IAudioClient failed: {e:?}"))
            })();

            self.complete(result)
        }
    }

    let keepalive = Arc::new(build_keepalive(pid)?);
    let pid_s = pid.to_string();
    let timeout_ms_s = timeout.as_millis().to_string();
    crate::recording::application::DEBUG_LOG.event(
        "debug",
        COMPONENT,
        "activate_process_loopback_audio_client",
        &[
            ("pid", pid_s.as_str()),
            ("timeout_ms", timeout_ms_s.as_str()),
        ],
    );
    let (tx, rx) = mpsc::channel::<Result<SendClient, String>>();
    let handler: IActivateAudioInterfaceCompletionHandler = CompletionHandler {
        sender: Mutex::new(Some(tx)),
        _keepalive: keepalive.clone(),
    }
    .into();

    let _op = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(keepalive.propvariant.as_ref() as *const _),
            &handler,
        )
    }
    .map_err(|e| format!("ActivateAudioInterfaceAsync failed: {e:?}"))?;

    crate::recording::application::DEBUG_LOG.event(
        "debug",
        COMPONENT,
        "activate_async_dispatched",
        &[("pid", pid_s.as_str())],
    );

    let client = rx
        .recv_timeout(timeout)
        .map_err(|_| "ActivateAudioInterfaceAsync timed out".to_string())?
        .map_err(|e| format!("process loopback activation failed for pid={pid}: {e}"))?
        .0;
    crate::recording::application::DEBUG_LOG.event(
        "debug",
        COMPONENT,
        "activate_async_completed",
        &[("pid", pid_s.as_str())],
    );
    Ok(client)
}
