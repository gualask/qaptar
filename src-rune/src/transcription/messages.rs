//! What the transcription capability tells the user, in Italian.

use qaptar_core::shared::kernel::error::AppError;
use qaptar_core::transcription::{
    ModelJobOutcome, ModelProgress,
    domain::{
        CatalogItem, EngineWarning, ModelError, REPLACED_RUNS_DIR, RunError, TranscriptionEvent,
        TranscriptionModel, TranscriptionOptions,
    },
};

use super::{Progress, RunStage};
use crate::ui::errors::UserText;

/// The text of a transcription rule error, when `error` is one.
pub fn rule_text(error: &AppError) -> Option<String> {
    error
        .rule::<ModelError>()
        .map(model_error_text)
        .or_else(|| error.rule::<RunError>().map(run_error_text))
}

fn model_error_text(error: &ModelError) -> String {
    match error {
        ModelError::Missing(item) => format!("Il {} non è sul computer.", file_name(*item)),
        ModelError::Download(reason) => format!("Download non riuscito: {reason}."),
    }
}

fn run_error_text(error: &RunError) -> String {
    match error {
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
        RunError::NoProfile => "Cartella dei lavori non disponibile.".into(),
    }
}

/// The model's name in the model list and in messages.
pub fn model_name(model: TranscriptionModel) -> &'static str {
    match model {
        TranscriptionModel::Cohere => "Accurato",
        TranscriptionModel::CohereNano => "Veloce",
    }
}

/// What the model trades, under its name in a menu.
pub fn model_trade(model: TranscriptionModel) -> &'static str {
    match model {
        TranscriptionModel::Cohere => "Il più preciso",
        TranscriptionModel::CohereNano => "Circa tre volte più veloce, perde qualche parola in più",
    }
}

/// What the model is and what it trades, where there is room for both.
pub fn model_detail(model: TranscriptionModel) -> String {
    let family = match model {
        TranscriptionModel::Cohere => "Cohere Transcribe 2",
        TranscriptionModel::CohereNano => "Cohere Transcribe 2 nano",
    };
    format!("{family}. {}.", model_trade(model))
}

/// What a transcription is made with, in a few words.
pub fn options_text(options: &TranscriptionOptions) -> String {
    let mut text = format!(
        "{} · {}",
        model_name(options.model),
        language_name(&options.language)
    );
    if options.speaker_lines {
        text.push_str(" · a capo");
    }
    text
}

/// How much choosing a file that is not on the computer would download.
pub fn to_download_text(bytes: u64) -> String {
    format!("{} da scaricare", size_text(bytes))
}

/// A language's name, from its code in `LANGUAGES`.
pub fn language_name(code: &str) -> &str {
    match code {
        "it" => "Italiano",
        "en" => "Inglese",
        "fr" => "Francese",
        "de" => "Tedesco",
        "es" => "Spagnolo",
        "pt" => "Portoghese",
        "nl" => "Olandese",
        "pl" => "Polacco",
        "el" => "Greco",
        "ar" => "Arabo",
        "ja" => "Giapponese",
        "zh" => "Cinese",
        "vi" => "Vietnamita",
        "ko" => "Coreano",
        other => other,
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

/// A catalog file's name in messages, the model's as in the model list.
/// Every name takes the article «il».
pub fn file_name(item: CatalogItem) -> String {
    match item {
        CatalogItem::Model(model) => format!("modello {}", model_name(model)),
        CatalogItem::SpeechDetector => "rilevatore del parlato".into(),
        CatalogItem::Diarizer => "riconoscitore dei parlanti".into(),
    }
}

/// What a file beside the model is for, which its name does not say.
fn file_purpose(item: CatalogItem) -> Option<&'static str> {
    match item {
        CatalogItem::Model(_) => None,
        CatalogItem::SpeechDetector => Some("che serve a ogni trascrizione"),
        CatalogItem::Diarizer => Some("che serve per andare a capo quando cambia chi parla"),
    }
}

/// The question before downloading a file a job needs, of `bytes`.
pub fn missing_file_question(item: CatalogItem, bytes: u64) -> String {
    let purpose = file_purpose(item).map_or_else(String::new, |purpose| format!(", {purpose},"));
    format!(
        "Il {}{purpose} non è sul computer. Scaricarlo ({})? Se lo hai già, scegli la \
         cartella che lo contiene.",
        file_name(item),
        size_text(bytes)
    )
}

/// The question before transcribing a WAV again in place of the run it has,
/// at `stage`, and the label of its confirmation.
pub fn restart_question(stage: RunStage, options: &TranscriptionOptions) -> (String, &'static str) {
    if matches!(stage, RunStage::Unreadable { .. }) {
        return (
            format!(
                "Il checkpoint e gli eventuali risultati verranno conservati nella cartella \
                 {REPLACED_RUNS_DIR}. Qaptar avvierà una nuova trascrizione dallo stesso WAV."
            ),
            "Archivia e trascrivi",
        );
    }
    (
        format!(
            "Trascrivere di nuovo il file con queste scelte: {}? Il testo nuovo prende il posto \
             di quello attuale, che resta nella cartella {REPLACED_RUNS_DIR} dei lavori.",
            options_text(options)
        ),
        "Trascrivi di nuovo",
    )
}

/// What the user is told when a transcription was stopped, with `left` as
/// the stage of the run the WAV has then.
pub fn stopped_text(left: Option<RunStage>) -> &'static str {
    match left {
        Some(RunStage::Unfinished) => "Trascrizione interrotta. Puoi riprendere dal checkpoint.",
        // It was to replace a run, which it had not touched yet.
        Some(RunStage::Finished) => "Trascrizione annullata: resta il testo di prima.",
        Some(RunStage::Unreadable { .. }) | None => "Trascrizione annullata.",
    }
}

/// What a job under way is doing, in a few words.
pub fn progress_text(progress: Option<&Progress>) -> String {
    match progress {
        Some(Progress::Download(progress)) => format!("Download · {}%", progress.percent),
        Some(Progress::Scan(progress)) => {
            format!("Verifica della cartella · {}%", progress.percent)
        }
        Some(Progress::Chunks(progress)) => format!("In corso · {}%", progress.percent),
        Some(Progress::Preparing) | None => "Preparazione…".into(),
    }
}

/// `progress_text` of a job on the models' files, with how much of a download
/// is done.
pub fn model_progress_text(progress: Option<&Progress>) -> String {
    let text = progress_text(progress);
    match progress {
        Some(Progress::Download(ModelProgress {
            done_bytes,
            total_bytes,
            ..
        })) => format!(
            "{text} ({} di {})",
            size_text(*done_bytes),
            size_text(*total_bytes)
        ),
        _ => text,
    }
}

/// How many of a run's chunks are done, left and failed.
pub fn chunks_text(total: usize, done: usize, failed: usize) -> String {
    let mut text = format!("{done} di {total} blocchi completati");
    let pending = total.saturating_sub(done + failed);
    if pending > 0 {
        text.push_str(&format!(" · {pending} in attesa"));
    }
    if failed > 0 {
        text.push_str(&format!(" · {failed} con errori"));
    }
    text
}

/// What the user is told once a download or a folder search ends.
pub fn model_job_text(outcome: &ModelJobOutcome) -> String {
    match outcome {
        ModelJobOutcome::Downloaded(model) => {
            format!("Modello {} scaricato.", model_name(*model))
        }
        ModelJobOutcome::Found(found) if found.is_empty() => {
            "Nessun file compatibile in questa cartella.".into()
        }
        ModelJobOutcome::Found(found) => {
            let names: Vec<_> = found.iter().map(|item| file_name(*item)).collect();
            format!("Trovato: {}.", names.join(", "))
        }
        ModelJobOutcome::Cancelled => "Operazione sul modello annullata.".into(),
        ModelJobOutcome::Failed(error) => error.as_ref().user_text(),
    }
}

/// Where the user finds what a warning leaves out.
const SEE_DIAGNOSTIC_LOG: &str = "Attiva il log diagnostico per i dettagli.";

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
        TranscriptionEvent::ModelReady { device, .. } => {
            format!("Modello pronto su {}", device_name(device))
        }
        TranscriptionEvent::OldRunArchived { .. } => "Lavoro precedente archiviato".into(),
        TranscriptionEvent::TranscribingChunk { number, total } => {
            format!("Trascrizione del blocco {number}/{total}")
        }
        TranscriptionEvent::ChunkWithoutSpeech { number, total, .. } => {
            format!("Blocco {number}/{total} senza parlato: saltato")
        }
        // The job ends with the chunk's error, which the user reads then.
        TranscriptionEvent::ChunkFailed { number, total, .. } => {
            format!("Blocco {number}/{total} non riuscito")
        }
        TranscriptionEvent::Cancelling => "Annullamento…".into(),
        TranscriptionEvent::FindingSpeakers => "Riconoscimento dei parlanti…".into(),
        TranscriptionEvent::SpeakersFound { speakers, turns } => {
            format!("Parlanti riconosciuti: {speakers}, in {turns} turni")
        }
        TranscriptionEvent::SpeakersNotFound { .. } => {
            format!("Parlanti non riconosciuti: il testo resta senza a capo. {SEE_DIAGNOSTIC_LOG}")
        }
        TranscriptionEvent::FinalizingTranscript => "Composizione del testo finale…".into(),
        TranscriptionEvent::EngineWarning(EngineWarning::SuspiciousTranscript { .. }) => {
            format!("Trascrizione sospetta per questo blocco: è vuota. {SEE_DIAGNOSTIC_LOG}")
        }
        TranscriptionEvent::EngineWarning(EngineWarning::PartialTranscript { .. }) => {
            format!(
                "Trascrizione parziale per questo blocco: il motore l'ha troncata. \
                 {SEE_DIAGNOSTIC_LOG}"
            )
        }
    }
}

/// Where the model computes, from the device the engine names: `MTL0`,
/// `Vulkan0`, `CPU`.
fn device_name(device: &str) -> String {
    if device.starts_with("MTL") {
        "GPU (Metal)".into()
    } else if device.starts_with("Vulkan") {
        "GPU (Vulkan)".into()
    } else if device == "CPU" {
        "CPU".into()
    } else {
        device.into()
    }
}

/// The log entry's path, for the events about a file.
pub fn event_path(event: &TranscriptionEvent) -> Option<String> {
    match event {
        TranscriptionEvent::DecodingWav { wav_path } => Some(wav_path.display().to_string()),
        TranscriptionEvent::OldRunArchived { dir } => Some(dir.display().to_string()),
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
    fn a_job_says_the_model_the_language_and_only_the_line_breaks_it_has() {
        let options = TranscriptionOptions {
            model: TranscriptionModel::CohereNano,
            language: "en".into(),
            speaker_lines: false,
        };
        assert_eq!(options_text(&options), "Veloce · Inglese");
        let with_lines = TranscriptionOptions {
            speaker_lines: true,
            ..options
        };
        assert_eq!(options_text(&with_lines), "Veloce · Inglese · a capo");
    }

    #[test]
    fn a_stopped_job_offers_to_resume_only_a_run_that_can_be() {
        assert!(stopped_text(Some(RunStage::Unfinished)).contains("riprendere"));
        for left in [
            None,
            Some(RunStage::Finished),
            Some(RunStage::Unreadable { recoverable: true }),
        ] {
            assert!(!stopped_text(left).contains("riprendere"), "{left:?}");
        }
    }

    #[test]
    fn the_chunks_left_and_failed_are_said_only_when_there_are_some() {
        assert_eq!(chunks_text(3, 3, 0), "3 di 3 blocchi completati");
        assert_eq!(
            chunks_text(5, 2, 1),
            "2 di 5 blocchi completati · 2 in attesa · 1 con errori"
        );
    }

    #[test]
    fn a_missing_model_is_named_as_in_the_list() {
        let error = AppError::from_rule(ModelError::Missing(CatalogItem::Model(
            TranscriptionModel::CohereNano,
        )));
        assert_eq!(
            rule_text(&error).as_deref(),
            Some("Il modello Veloce non è sul computer.")
        );
    }

    #[test]
    fn the_question_for_a_file_beside_the_model_says_what_it_is_for() {
        assert_eq!(
            missing_file_question(
                CatalogItem::Model(TranscriptionModel::Cohere),
                1_404_711_296
            ),
            "Il modello Accurato non è sul computer. Scaricarlo (1,4 GB)? Se lo hai già, scegli \
             la cartella che lo contiene."
        );
        assert_eq!(
            missing_file_question(CatalogItem::Diarizer, 108_664_384),
            "Il riconoscitore dei parlanti, che serve per andare a capo quando cambia chi \
             parla, non è sul computer. Scaricarlo (109 MB)? Se lo hai già, scegli la cartella \
             che lo contiene."
        );
    }

    #[test]
    fn a_folder_search_names_the_models_and_the_speech_detector_it_found() {
        let found = ModelJobOutcome::Found(vec![
            CatalogItem::Model(TranscriptionModel::CohereNano),
            CatalogItem::SpeechDetector,
        ]);
        assert_eq!(
            model_job_text(&found),
            "Trovato: modello Veloce, rilevatore del parlato."
        );
    }

    #[test]
    fn a_chunk_without_speech_is_logged_as_skipped() {
        let event = TranscriptionEvent::ChunkWithoutSpeech {
            number: 3,
            total: 40,
            audio_s: 30.0,
        };
        assert!(matches!(event.level(), LogLevel::Info));
        assert_eq!(event_text(&event), "Blocco 3/40 senza parlato: saltato");
    }

    #[test]
    fn every_language_has_an_italian_name() {
        use qaptar_core::transcription::domain::LANGUAGES;
        for code in LANGUAGES {
            assert_ne!(language_name(code), code);
        }
    }

    #[test]
    fn the_device_reads_as_gpu_or_cpu() {
        let ready = |device: &str| {
            event_text(&TranscriptionEvent::ModelReady {
                repo_id: "repo".into(),
                revision: "rev".into(),
                device: device.into(),
            })
        };
        assert_eq!(ready("MTL0"), "Modello pronto su GPU (Metal)");
        assert_eq!(ready("Vulkan0"), "Modello pronto su GPU (Vulkan)");
        assert_eq!(ready("CPU"), "Modello pronto su CPU");
    }

    #[test]
    fn a_failed_chunk_is_logged_with_its_position_and_without_the_core_error() {
        let event = TranscriptionEvent::ChunkFailed {
            number: 2,
            total: 5,
            error: "decoder failed".into(),
        };
        assert!(matches!(event.level(), LogLevel::Error));
        assert_eq!(event_text(&event), "Blocco 2/5 non riuscito");
    }

    #[test]
    fn engine_warnings_leave_the_decoder_state_to_the_log() {
        let event = TranscriptionEvent::EngineWarning(EngineWarning::SuspiciousTranscript {
            details: "kind=empty".into(),
        });
        assert!(matches!(event.level(), LogLevel::Warn));
        assert!(event.to_string().contains("kind=empty"));
        assert!(!event_text(&event).contains("kind=empty"));
    }

    #[test]
    fn speakers_not_found_are_a_warning_that_leaves_the_error_to_the_log() {
        let event = TranscriptionEvent::SpeakersNotFound {
            error: "diarizer out of memory".into(),
        };
        assert!(matches!(event.level(), LogLevel::Warn));
        assert!(event.to_string().contains("diarizer out of memory"));
        assert_eq!(
            event_text(&event),
            "Parlanti non riconosciuti: il testo resta senza a capo. Attiva il log diagnostico \
             per i dettagli."
        );
    }

    #[test]
    fn a_partial_transcript_is_a_warning_that_says_the_engine_cut_it() {
        let event = TranscriptionEvent::EngineWarning(EngineWarning::PartialTranscript {
            details: "cut short, 34.0 s of audio".into(),
        });
        assert!(matches!(event.level(), LogLevel::Warn));
        assert!(event.to_string().contains("cut short, 34.0 s of audio"));
        assert_eq!(
            event_text(&event),
            "Trascrizione parziale per questo blocco: il motore l'ha troncata. Attiva il log \
             diagnostico per i dettagli."
        );
    }
}
