use windows::Win32::Foundation::{
    CloseHandle, HANDLE, WAIT_EVENT, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::Threading::{
    CreateEventW, WaitForMultipleObjects, WaitForSingleObject,
};

pub(super) struct AutoResetEvent(HANDLE);

impl AutoResetEvent {
    pub(super) fn create() -> Result<Self, String> {
        let handle = unsafe { CreateEventW(None, false, false, None) }
            .map_err(|e| format!("CreateEventW failed: {e:?}"))?;
        if handle.is_invalid() {
            return Err("CreateEventW returned invalid handle".to_string());
        }
        Ok(Self(handle))
    }

    pub(super) fn raw(&self) -> HANDLE {
        self.0
    }

    pub(super) fn wait(&self, timeout_ms: u32, label: &str) -> Result<bool, String> {
        let wait = unsafe { WaitForSingleObject(self.0, timeout_ms) };
        match wait {
            WAIT_OBJECT_0 => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            _ => Err(format!("WaitForSingleObject({label}) failed: {wait:?}")),
        }
    }

    /// Waits for either event to be signaled. Returns which event woke up the wait.
    pub(super) fn wait_any(
        a: &AutoResetEvent,
        b: &AutoResetEvent,
        timeout_ms: u32,
        label: &str,
    ) -> Result<WaitAny, String> {
        // WAIT_OBJECT_0..WAIT_OBJECT_0+1 map to handles[0..1].
        let handles = [a.0, b.0];
        let wait = unsafe { WaitForMultipleObjects(&handles, false, timeout_ms) };
        let wait_second = WAIT_EVENT(WAIT_OBJECT_0.0.saturating_add(1));
        match wait {
            v if v == WAIT_OBJECT_0 => Ok(WaitAny::First),
            v if v == wait_second => Ok(WaitAny::Second),
            WAIT_TIMEOUT => Ok(WaitAny::Timeout),
            WAIT_FAILED => Err(format!("WaitForMultipleObjects({label}) failed")),
            other => Err(format!(
                "WaitForMultipleObjects({label}) unexpected result: {other:?}"
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WaitAny {
    First,
    Second,
    Timeout,
}

impl Drop for AutoResetEvent {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
