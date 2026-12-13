//! The maintenance rows of the models: each with its size and whether it is
//! on the computer, then what else can be done with them.

use qaptar_core::transcription::{ModelJob, ModelStatus};
use rune::{El, row};

use super::{TranscriptionHost, TranscriptionScreen, handlers, messages, model_handlers};
use crate::ui::{
    buttons::{button, danger_button},
    layout::{block, field},
    widgets::caption,
};

pub fn fields<S: TranscriptionHost>(screen: &TranscriptionScreen) -> Vec<El> {
    let mut rows: Vec<El> = screen
        .models
        .iter()
        .map(|status| model::<S>(screen, status))
        .collect();
    if rows.is_empty() {
        rows.push(block(caption("Ricerca dei modelli…")));
    }
    rows.push(search::<S>(screen));
    rows.push(field(
        "Rilascia modello",
        Some("Libera la memoria occupata dal modello; si ricarica alla prossima trascrizione."),
        button(
            "Rilascia",
            !screen.busy(),
            model_handlers::release_model::<S>,
        ),
    ));
    rows
}

fn model<S: TranscriptionHost>(screen: &TranscriptionScreen, status: &ModelStatus) -> El {
    let model = status.model;
    let mut description = messages::model_detail(model);
    let control = if screen.model_job == Some(ModelJob::Download(model)) {
        let progress = messages::model_progress_text(screen.progress.as_ref());
        description = format!("{description} {progress}");
        danger_button("Annulla", screen.cancellable(), handlers::cancel::<S>)
    } else if status.present {
        caption("Presente")
    } else {
        button("Scarica", !screen.busy(), move |state: &mut S, _| {
            model_handlers::download(state, model)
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
        (
            messages::model_progress_text(screen.progress.as_ref()),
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
