//! What the transcription capability tells the user, in Italian.

use qaptar_core::shared::kernel::error::AppError;
use qaptar_core::transcription::{
    ModelJobOutcome, ModelProgress,
    domain::{ModelError, ParakeetResolvedPrecision, RunError, TranscriptionEvent},
};

use crate::ui::errors::UserText;

/// The text of a transcription rule error, when `error` is one.
pub fn rule_text(error: &AppError) -> Option<String> {
    if let Some(error) = error.rule::<ModelError>() {
        return Some(match error {
            ModelError::Missing(precision) => {
                format!(
                    "Il modello {} non è sul computer.",
                    variant_name(*precision)
                )
            }
            ModelError::Download(reason) => {
                format!("Download del modello non riuscito: {reason}.")
            }
        });
    }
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

/// The variant's name in the model list.
pub fn variant_name(precision: ParakeetResolvedPrecision) -> &'static str {
    match precision {
        ParakeetResolvedPrecision::Balanced => "Bilanciato",
        ParakeetResolvedPrecision::Quality => "Qualità",
    }
}

/// What the variant trades, under its name.
pub fn variant_detail(precision: ParakeetResolvedPrecision) -> &'static str {
    match precision {
        ParakeetResolvedPrecision::Balanced => "INT8: veloce e leggero, per ogni computer.",
        ParakeetResolvedPrecision::Quality => "FP32: un po' più preciso, più lento e pesante.",
    }
}

/// A size as the user reads it: 725 MB, 2,5 GB.
pub fn size_text(bytes: u64) -> String {
    const MB: f64 = 1_000_000.;
    let mb = bytes as f64 / MB;
    if mb < 1000. {
        format!("{mb:.0} MB")
    } else {
        format!("{:.1} GB", mb / 1000.).replace('.', ",")
    }
}

/// The question before downloading a variant a job needs.
pub fn missing_model_question(precision: ParakeetResolvedPrecision, bytes: u64) -> String {
    format!(
        "Il modello {} non è sul computer. Scaricarlo ({})? Se lo hai già, scegli la \
         cartella che lo contiene.",
        variant_name(precision),
        size_text(bytes)
    )
}

pub fn download_progress_text(progress: &ModelProgress) -> String {
    format!(
        "Download del modello · {}% ({} di {})",
        progress.percent,
        size_text(progress.done_bytes),
        size_text(progress.total_bytes)
    )
}

pub fn scan_progress_text(progress: &ModelProgress) -> String {
    format!("Verifica della cartella · {}%", progress.percent)
}

/// What the user is told once a download or a folder search ends.
pub fn model_job_text(outcome: &ModelJobOutcome) -> String {
    match outcome {
        ModelJobOutcome::Downloaded(precision) => {
            format!("Modello {} scaricato.", variant_name(*precision))
        }
        ModelJobOutcome::Found(found) if found.is_empty() => {
            "Nessun modello compatibile in questa cartella.".into()
        }
        ModelJobOutcome::Found(found) => {
            let names: Vec<_> = found.iter().map(|p| variant_name(*p)).collect();
            format!("Trovato: {}.", names.join(", "))
        }
        ModelJobOutcome::Cancelled => "Operazione sul modello annullata.".into(),
        ModelJobOutcome::Failed(error) => error.as_ref().user_text(),
    }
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
    fn sizes_read_in_megabytes_then_in_gigabytes_with_a_comma() {
        assert_eq!(size_text(724_798_831), "725 MB");
        assert_eq!(size_text(2_549_805_858), "2,5 GB");
    }

    #[test]
    fn a_missing_model_names_its_variant() {
        let error = AppError::from_rule(ModelError::Missing(ParakeetResolvedPrecision::Quality));
        assert_eq!(
            rule_text(&error).as_deref(),
            Some("Il modello Qualità non è sul computer.")
        );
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
