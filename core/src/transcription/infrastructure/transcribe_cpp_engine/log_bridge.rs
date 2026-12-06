//! Sends transcribe.cpp's and ggml's messages to the transcription's
//! diagnostic log, which writes them only while it is on.

use crate::transcription::application::DEBUG_LOG;

struct DebugLogBridge;

static BRIDGE: DebugLogBridge = DebugLogBridge;

const COMPONENT: &str = "transcribe.cpp";

impl log::Log for DebugLogBridge {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.target() == "transcribe_cpp"
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let level = match record.level() {
            log::Level::Error => "error",
            log::Level::Warn => "warn",
            _ => "info",
        };
        DEBUG_LOG.event(level, COMPONENT, record.args().to_string(), &[]);
    }

    fn flush(&self) {}
}

/// Call once, before any model loads. Without it the native library writes
/// to stderr.
pub(super) fn route_native_logs() {
    if log::set_logger(&BRIDGE).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    transcribe_cpp::init_logging();
}
