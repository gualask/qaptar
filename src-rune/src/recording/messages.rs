//! What the recording capability tells the user, in Italian.

use qaptar_core::{
    recording::domain::{CaptureError, RecordingFailure, STOP_TIMEOUT},
    shared::kernel::error::AppError,
};

use crate::ui::errors::UserText;

/// The text of a capture rule error, when `error` is one.
pub fn rule_text(error: &AppError) -> Option<String> {
    Some(match error.rule::<CaptureError>()? {
        CaptureError::NoAppSelected => {
            "Scegli l'app da registrare, oppure passa all'audio di sistema.".into()
        }
        CaptureError::AppNotRunning => "L'app scelta non è in esecuzione.".into(),
    })
}

/// A stop that came before the capture started, as while waiting for the app's audio.
pub const STOPPED_BEFORE_CAPTURE: &str =
    "Registrazione fermata prima che iniziasse la cattura: nessun WAV salvato.";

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
        "Il WAV parziale è stato conservato; riavvia qaptar per liberare il dispositivo \
         audio: {path}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_errors_read_in_italian_and_other_errors_are_left_to_the_shared_texts() {
        let error = AppError::from_rule(CaptureError::AppNotRunning);
        assert_eq!(
            rule_text(&error).as_deref(),
            Some("L'app scelta non è in esecuzione.")
        );
        assert_eq!(rule_text(&AppError::busy("already recording")), None);
    }
}
