#[cfg(windows)]
pub struct ComMtaGuard {
    initialized: bool,
}

#[cfg(windows)]
impl ComMtaGuard {
    pub fn new() -> Result<Self, String> {
        use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

        match unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() } {
            Ok(()) => Ok(Self { initialized: true }),
            Err(e) if e.code() == RPC_E_CHANGED_MODE => {
                // The thread is already initialized as STA. That's fine for our use-cases, but we
                // must not call CoUninitialize() since we didn't initialize it.
                Ok(Self { initialized: false })
            }
            Err(e) => Err(format!("CoInitializeEx failed: {e:?}")),
        }
    }

    /// Best-effort COM initialization: continues even if COM init fails.
    /// Useful for diagnostics paths where failing to probe should not break the caller.
    pub fn try_new() -> Self {
        use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

        let initialized = match unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() } {
            Ok(()) => true,
            Err(e) if e.code() == RPC_E_CHANGED_MODE => false,
            Err(_) => false,
        };
        Self { initialized }
    }
}

#[cfg(windows)]
impl Drop for ComMtaGuard {
    fn drop(&mut self) {
        if self.initialized {
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}

#[cfg(not(windows))]
pub struct ComMtaGuard;

#[cfg(not(windows))]
impl ComMtaGuard {
    pub fn new() -> Result<Self, String> {
        Ok(Self)
    }

    pub fn try_new() -> Self {
        Self
    }
}
