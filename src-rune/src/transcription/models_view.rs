//! The model's variants in the settings, in place of a precision choice:
//! each with its size, whether it is on the computer, and what can be done.

use qaptar_core::transcription::{
    ModelJob, ModelStatus,
    domain::{ParakeetPrecisionOverride, ParakeetResolvedPrecision},
};
use rune::{El, row};

use super::{Progress, TranscriptionHost, TranscriptionScreen, handlers, messages, model_handlers};
use crate::ui::widgets::{button, caption, danger_button, field, primary_button};

pub fn rows<S: TranscriptionHost>(
    screen: &TranscriptionScreen,
    selected: ParakeetPrecisionOverride,
) -> Vec<El> {
    let selected = match selected {
        ParakeetPrecisionOverride::Quality => ParakeetResolvedPrecision::Quality,
        _ => ParakeetResolvedPrecision::Balanced,
    };
    let mut rows: Vec<El> = screen
        .models
        .iter()
        .map(|status| variant::<S>(screen, status, status.precision == selected))
        .collect();
    rows.push(search::<S>(screen));
    rows
}

fn variant<S: TranscriptionHost>(
    screen: &TranscriptionScreen,
    status: &ModelStatus,
    selected: bool,
) -> El {
    let precision = status.precision;
    let idle = !screen.busy();
    let downloading = screen.model_job == Some(ModelJob::Download(precision));
    let state = match (&screen.progress, downloading) {
        (Some(Progress::Download(progress)), true) => {
            format!("Download · {}%", progress.percent)
        }
        (_, true) => "Download…".into(),
        _ if status.present => "Presente".into(),
        _ => "Non trovato".into(),
    };
    let mut words = vec![state];
    if selected {
        words.insert(0, "In uso".into());
    }
    let description = format!(
        "{} {}.",
        messages::variant_detail(precision),
        words.join(" · ")
    );
    let control = if downloading {
        danger_button("Annulla", !screen.cancelling(), handlers::cancel::<S>)
    } else if !status.present {
        primary_button("Scarica", idle, move |state: &mut S, _| {
            model_handlers::download(state, precision)
        })
    } else if selected {
        caption("In uso")
    } else {
        button("Usa", true, move |state: &mut S, _| {
            model_handlers::use_variant(state, precision)
        })
    };
    field(
        &format!(
            "{} · {}",
            messages::variant_name(precision),
            messages::size_text(status.total_bytes)
        ),
        Some(&description),
        row().key(format!("model-{precision:?}")).child(control),
    )
}

fn search<S: TranscriptionHost>(screen: &TranscriptionScreen) -> El {
    let scanning = matches!(screen.model_job, Some(ModelJob::Scan(_)));
    let (description, control) = if scanning {
        let words = match &screen.progress {
            Some(Progress::Scan(progress)) => messages::scan_progress_text(progress),
            _ => "Ricerca dei file del modello…".into(),
        };
        (
            words,
            danger_button("Annulla", !screen.cancelling(), handlers::cancel::<S>),
        )
    } else {
        (
            "Se il modello è già sul computer, scegli la cartella che lo contiene: Qaptar \
             lo riconosce anche con altri nomi e lo usa da lì."
                .into(),
            button(
                "Scegli cartella…",
                !screen.busy(),
                model_handlers::choose_folder::<S>,
            ),
        )
    };
    field(
        "Modello già scaricato",
        Some(&description),
        row().key("model-search").child(control),
    )
}
