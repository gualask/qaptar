//! What the transcription capability tells the user, in Italian.

use qaptar_core::shared::kernel::error::AppError;
use qaptar_core::transcription::domain::{RunError, TranscriptionEvent};

/// The text of a transcription rule error, when `error` is one.
pub fn rule_text(error: &AppError) -> Option<String> {
    Some(match error.rule::<RunError>()? {
        RunError::WavMissing(path) => format!("Il WAV non esiste: {}.", path.display()),
        RunError::WavChanged(_) => {
            "Il WAV è cambiato dopo l'avvio del lavoro: il checkpoint non vale più.".into()
        }
        RunError::CheckpointInvalid(_) => "Il checkpoint del lavoro è danneggiato.".into(),
        RunError::CheckpointVersion(version) => {
            format!("Il checkpoint è di una versione non supportata ({version}).")
        }
        RunError::CheckpointOfAnotherWav => {
            "Il checkpoint selezionato appartiene a un altro WAV.".into()
        }
        RunError::RunNotInProfile => {
            "Il lavoro selezionato non appartiene a questo profilo.".into()
        }
        RunError::ChunkNotFound(index) => format!("Blocco {index} non trovato nel lavoro."),
        RunError::NoProfile => "Cartella dei lavori non disponibile.".into(),
    })
}

/// The log line of a job event.
pub fn event_text(event: &TranscriptionEvent) -> String {
    match event {
        TranscriptionEvent::DecodingWav { .. } => "Decodifica del WAV…".into(),
        TranscriptionEvent::WavDecoded { duration_s } => {
            format!("WAV decodificato ({duration_s:.1} s)")
        }
        TranscriptionEvent::AudioStats {
            peak_abs,
            rms,
            mean,
        } => format!(
            "Statistiche audio (mono 16 kHz): picco {peak_abs:.4}, RMS {rms:.4}, media {mean:.5}"
        ),
        TranscriptionEvent::ResolvingModel => "Preparazione del modello…".into(),
        TranscriptionEvent::ModelReady { repo_id, revision } => {
            format!("Modello pronto: {repo_id}@{revision}")
        }
        TranscriptionEvent::TranscribingChunk { number, total } => {
            format!("Trascrizione del blocco {number}/{total}")
        }
        TranscriptionEvent::ChunkFailed {
            number,
            total,
            error,
        } => format!("Blocco {number}/{total} non riuscito: {error}"),
        TranscriptionEvent::Cancelling => "Annullamento…".into(),
        TranscriptionEvent::FinalizingTranscript => "Composizione del testo finale…".into(),
        TranscriptionEvent::KvCacheFallback => "Problema con la cache KV: uso la decodifica di \
             riserva. Attiva il log diagnostico per i dettagli."
            .into(),
        TranscriptionEvent::EngineWarning(warning) => format!("Avviso del motore: {warning}"),
    }
}

/// The log entry's path, for the events about a file.
pub fn event_path(event: &TranscriptionEvent) -> Option<String> {
    match event {
        TranscriptionEvent::DecodingWav { wav_path } => Some(wav_path.display().to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use qaptar_core::shared::kernel::logging::LogLevel;

    use super::*;

    #[test]
    fn run_errors_read_in_italian_and_other_errors_are_left_to_the_shared_texts() {
        let error = AppError::from_rule(RunError::CheckpointOfAnotherWav);
        assert_eq!(
            rule_text(&error).as_deref(),
            Some("Il checkpoint selezionato appartiene a un altro WAV.")
        );
        assert_eq!(rule_text(&AppError::busy("already transcribing")), None);
    }

    #[test]
    fn a_failed_chunk_is_logged_as_an_error_with_its_position() {
        let event = TranscriptionEvent::ChunkFailed {
            number: 2,
            total: 5,
            error: "decoder failed".into(),
        };
        assert!(matches!(event.level(), LogLevel::Error));
        assert_eq!(
            event_text(&event),
            "Blocco 2/5 non riuscito: decoder failed"
        );
    }
}
