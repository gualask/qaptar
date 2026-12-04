/// The capture failures the user is told about by name. The text here is
/// English, for logs; the shell writes its own.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CaptureError {
    #[error("select an app (app capture) or switch to system-mix")]
    NoAppSelected,
    #[error("selected app not found (is it running?)")]
    AppNotRunning,
}
