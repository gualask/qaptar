pub(crate) mod capture_target;
pub mod diagnostics;
pub mod ports;
pub mod preferences;
pub mod service;
pub mod system_query;
pub mod types;

/// The diagnostic log of the recording job, next to its WAV.
pub static DEBUG_LOG: crate::shared::kernel::diagnostic::debug_log::DebugLog =
    crate::shared::kernel::diagnostic::debug_log::DebugLog::new();
