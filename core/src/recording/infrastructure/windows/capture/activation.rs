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

use crate::recording::infrastructure::windows::com::ComMtaGuard;

const COMPONENT: &str = "activation";

pub fn activate_process_loopback_audio_client(pid: u32) -> Result<IAudioClient, String> {
    activate_process_loopback_audio_client_with_timeout(pid, Duration::from_secs(5))
}

pub fn activate_process_loopback_audio_client_with_timeout(
    pid: u32,
    timeout: Duration,
) -> Result<IAudioClient, String> {
    let _com = ComMtaGuard::new()?;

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
            Some(params.propvariant.as_ref() as *const _),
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

/// The parameters COM reads through `propvariant`, a `VT_BLOB` that points
/// into `params`. The docs say neither who owns them nor how long they must
/// live; Microsoft's ApplicationLoopback sample keeps them on its stack, never
/// frees them and waits for the completion. Here the completion handler holds
/// a reference, so they outlive a caller that stopped waiting.
struct ActivationParams {
    _params: Box<AUDIOCLIENT_ACTIVATION_PARAMS>,
    propvariant: Box<PROPVARIANT>,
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
        let propvariant = Box::new(PROPVARIANT {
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
        let op = activateoperation.ok()?;
        unsafe { op.GetActivateResult(&mut hr, &mut unk) }?;
        self.complete(activated_client(hr, unk))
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
