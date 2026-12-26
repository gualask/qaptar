use std::mem::{ManuallyDrop, size_of};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use windows::Win32::Foundation::E_POINTER;
use windows::Win32::Media::Audio::{
    AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0,
    AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS,
    ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
    IAudioClient, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
    VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
};
use windows::Win32::System::Com::BLOB;
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{HRESULT, IUnknown, Interface, implement};

use crate::recording::infrastructure::windows::com::{ComMtaGuard, STUCK_CALL_TIMEOUT};

const COMPONENT: &str = "activation";

/// Release the probe client while this thread is still in the MTA.
pub fn probe_process_loopback(pid: u32) -> Result<(), String> {
    let com = ComMtaGuard::new()?;
    activate(&com, pid, STUCK_CALL_TIMEOUT).map(drop)
}

pub(super) fn activate_process_loopback_audio_client(
    com: &ComMtaGuard,
    pid: u32,
) -> Result<IAudioClient, String> {
    activate(com, pid, Duration::from_secs(5))
}

fn activate(_com: &ComMtaGuard, pid: u32, timeout: Duration) -> Result<IAudioClient, String> {
    let params = Arc::new(ActivationParams::new(pid));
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
        _params: params.clone(),
    }
    .into();

    let _op = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&*params.propvariant),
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

    let Ok(completed) = rx.recv_timeout(timeout) else {
        // "Applications must not free the object implementing the
        // IActivateAudioInterfaceCompletionHandler until the completion
        // handler callback has executed" (ActivateAudioInterfaceAsync). It
        // has not, and may never: our reference to the handler, and the
        // parameters it holds, stay alive.
        std::mem::forget(handler);
        return Err("ActivateAudioInterfaceAsync timed out".to_string());
    };
    let client = completed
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

/// The completion handler keeps both the variant and its payload alive
/// even if the caller stops waiting.
struct ActivationParams {
    _params: Box<AUDIOCLIENT_ACTIVATION_PARAMS>,
    // The VT_BLOB borrows the box. PROPVARIANT::drop calls PropVariantClear,
    // which would free the same bytes a second time with the COM allocator.
    propvariant: ManuallyDrop<PROPVARIANT>,
}

// SAFETY: COM calls the completion handler from a worker thread of the MTA,
// and the activation runs in the MTA too (`ComMtaGuard`): the parameters are
// only read by COM, and the handler and the caller hand the client over
// between MTA threads, where COM interfaces may be used from any thread.
unsafe impl Send for ActivationParams {}
unsafe impl Sync for ActivationParams {}

impl ActivationParams {
    /// Loopback of `pid` and of the processes it started.
    fn new(pid: u32) -> Self {
        let mut params = Box::new(AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: pid,
                    ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                },
            },
        });
        let blob = BLOB {
            cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
            pBlobData: (&raw mut *params).cast::<u8>(),
        };
        let propvariant = ManuallyDrop::new(PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_BLOB,
                    wReserved1: 0,
                    wReserved2: 0,
                    wReserved3: 0,
                    Anonymous: PROPVARIANT_0_0_0 { blob },
                }),
            },
        });
        Self {
            _params: params,
            propvariant,
        }
    }
}

/// The activated client, on its way from COM's worker thread to the caller;
/// both live in the MTA (see `ActivationParams`).
struct SendClient(IAudioClient);
unsafe impl Send for SendClient {}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct CompletionHandler {
    sender: Mutex<Option<mpsc::Sender<Result<SendClient, String>>>>,
    _params: Arc<ActivationParams>,
}

impl CompletionHandler_Impl {
    fn complete(&self, result: Result<SendClient, String>) -> windows::core::Result<()> {
        if let Some(tx) = self.sender.lock().ok().and_then(|mut sender| sender.take()) {
            let _ = tx.send(result);
        }
        Ok(())
    }
}

#[allow(non_snake_case)]
impl IActivateAudioInterfaceCompletionHandler_Impl for CompletionHandler_Impl {
    fn ActivateCompleted(
        &self,
        activateoperation: windows::core::Ref<'_, IActivateAudioInterfaceAsyncOperation>,
    ) -> windows::core::Result<()> {
        let mut hr = HRESULT(0);
        let mut unk: Option<IUnknown> = None;
        // A failed call is also a completion. Wake the waiter with the
        // original error instead of letting it time out.
        let result = activateoperation
            .ok()
            .and_then(|op| unsafe { op.GetActivateResult(&mut hr, &mut unk) })
            .map_err(|e| format!("GetActivateResult failed: {e:?}"))
            .and_then(|()| activated_client(hr, unk));
        self.complete(result)
    }
}

/// The client an activation produced, or why it produced none.
fn activated_client(hr: HRESULT, unk: Option<IUnknown>) -> Result<SendClient, String> {
    hr.ok()
        .map_err(|e| format!("activate result failed: {e:?}"))?;
    let unk = unk.ok_or_else(|| format!("activate returned null interface ({E_POINTER:?})"))?;
    unk.cast::<IAudioClient>()
        .map(SendClient)
        .map_err(|e| format!("cast to IAudioClient failed: {e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::E_FAIL;
    use windows::Win32::Media::Audio::IActivateAudioInterfaceAsyncOperation_Impl;

    #[test]
    fn the_blob_borrows_the_payload_until_the_last_reference_is_released() {
        let caller = Arc::new(ActivationParams::new(42));
        let callback = Arc::clone(&caller);
        drop(caller);

        assert_eq!(callback.propvariant.vt(), VT_BLOB);
        let blob = unsafe { callback.propvariant.Anonymous.Anonymous.Anonymous.blob };
        assert_eq!(
            blob.cbSize as usize,
            size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>()
        );
        assert_eq!(
            blob.pBlobData.cast_const(),
            (&raw const *callback._params).cast()
        );
        let params = unsafe { callback._params.Anonymous.ProcessLoopbackParams };
        assert_eq!(params.TargetProcessId, 42);
        assert_eq!(
            params.ProcessLoopbackMode,
            PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE
        );
        // This used to free the box twice, once through PropVariantClear.
        drop(callback);
    }

    #[implement(IActivateAudioInterfaceAsyncOperation)]
    struct FailedOperation;

    #[allow(non_snake_case)]
    impl IActivateAudioInterfaceAsyncOperation_Impl for FailedOperation_Impl {
        fn GetActivateResult(
            &self,
            _: *mut HRESULT,
            _: windows::core::OutRef<'_, IUnknown>,
        ) -> windows::core::Result<()> {
            Err(E_FAIL.into())
        }
    }

    #[test]
    fn a_failed_get_activate_result_wakes_the_waiter() {
        let (tx, rx) = mpsc::channel();
        let handler: IActivateAudioInterfaceCompletionHandler = CompletionHandler {
            sender: Mutex::new(Some(tx)),
            _params: Arc::new(ActivationParams::new(42)),
        }
        .into();
        let op: IActivateAudioInterfaceAsyncOperation = FailedOperation.into();
        unsafe { handler.ActivateCompleted(&op) }.unwrap();
        assert!(matches!(rx.try_recv(), Ok(Err(e)) if e.contains("GetActivateResult")));
    }
}
