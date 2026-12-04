//! What the recording capability tells the user, in Italian.

use qaptar_core::recording::domain::{RecordingFailure, STOP_TIMEOUT};

use crate::ui::errors::UserText;

pub fn failure_text(failure: &RecordingFailure) -> String {
    match failure {
        RecordingFailure::ForceStopped => "Registrazione fermata forzatamente.".into(),
        RecordingFailure::StopTimedOut => format!(
            "La registrazione non si è fermata entro {} s ed è stata interrotta.",
            STOP_TIMEOUT.as_secs()
        ),
        RecordingFailure::Capture(error) => error.as_ref().user_text(),
    }
}

/// The warning about the WAV a forced stop left behind.
pub fn partial_wav_text(path: &str) -> String {
    format!(
        "Il WAV parziale potrebbe richiedere una riparazione; riavvia qaptar per liberare \
         il dispositivo audio: {path}"
    )
}
