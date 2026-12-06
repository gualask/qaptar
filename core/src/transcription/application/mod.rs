pub mod ports;
pub mod preferences;
mod runs;
pub mod service;
pub mod types;
pub(crate) mod wav_decode;

/// The diagnostic log of the transcription job, next to its WAV.
pub static DEBUG_LOG: crate::shared::kernel::diagnostic::debug_log::DebugLog =
    crate::shared::kernel::diagnostic::debug_log::DebugLog::new();
