use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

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
}

impl Drop for AutoResetEvent {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
