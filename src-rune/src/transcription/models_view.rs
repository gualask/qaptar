//! The models in the settings: each with its size, whether it is on the
//! computer, and what can be done with it.

use qaptar_core::transcription::{ModelJob, ModelStatus, domain::TranscriptionModel};
use rune::{El, row};

use super::{Progress, TranscriptionHost, TranscriptionScreen, handlers, messages, model_handlers};
use crate::ui::widgets::{block, button, caption, danger_button, field, primary_button};

pub fn rows<S: TranscriptionHost>(
    screen: &TranscriptionScreen,
    selected: TranscriptionModel,
) -> Vec<El> {
    let mut rows: Vec<El> = screen
        .models
        .iter()
        .map(|status| model::<S>(screen, status, status.model == selected))
        .collect();
    if rows.is_empty() {
        rows.push(block(caption("Ricerca dei modelli…")));
    }
    rows.push(search::<S>(screen));
    rows
}

fn model<S: TranscriptionHost>(
    screen: &TranscriptionScreen,
    status: &ModelStatus,
    selected: bool,
) -> El {
    let model = status.model;
    let idle = !screen.busy();
    let downloading = screen.model_job == Some(ModelJob::Download(model));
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
    let description = format!("{} {}.", messages::model_detail(model), words.join(" · "));
    let control = if downloading {
        danger_button("Annulla", screen.cancellable(), handlers::cancel::<S>)
    } else if !status.present {
        primary_button("Scarica", idle, move |state: &mut S, _| {
            model_handlers::download(state, model)
        })
    } else if selected {
        caption("In uso")
    } else {
        button("Usa", true, move |state: &mut S, _| {
            model_handlers::use_model(state, model)
        })
    };
    field(
        &format!(
            "{} · {}",
            messages::model_name(model),
            messages::size_text(status.total_bytes)
        ),
        Some(&description),
        row().key(format!("model-{model:?}")).child(control),
    )
}

fn search<S: TranscriptionHost>(screen: &TranscriptionScreen) -> El {
    let scanning = matches!(screen.model_job, Some(ModelJob::Scan(_)));
    let (description, control) = if scanning {
        let words = match &screen.progress {
            Some(Progress::Scan(progress)) => messages::scan_progress_text(progress),
            _ => "Ricerca dei file dei modelli…".into(),
        };
        (
            words,
            danger_button("Annulla", screen.cancellable(), handlers::cancel::<S>),
        )
    } else {
        (
            "Se un modello è già sul computer, scegli la cartella che lo contiene: Qaptar \
             lo riconosce anche con un altro nome e lo usa da lì."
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
