//! The strip over the jobs: the WAV, what a new transcription is made with,
//! and the action for the WAV as it stands.

use qaptar_core::transcription::{
    ModelStatus,
    domain::{
        CatalogItem, LANGUAGES, TranscriptionModel, TranscriptionOptions, catalog_file,
        catalog_models,
    },
};
use rune::El;
use rune_kit::MenuItem;

use super::{
    RunStage, TranscriptionHost, TranscriptionScreen, handlers, messages, model_handlers,
    settings_handlers, wav_handlers,
};
use crate::ui::{
    buttons::{button, danger_button, primary_button},
    layout::toolbar,
    menu_chip::{MenuChip, MenuRow},
    select_chip::SelectChip,
    widgets::{chip, name, switch},
};

pub fn render<S: TranscriptionHost>(state: &S, layer: &mut Vec<El>) -> El {
    let screen = state.transcription();
    let ready = screen.ready();
    let mut chips = vec![wav::<S>(state, ready, layer)];
    if let Some(options) = screen.options() {
        chips.push(model::<S>(screen, options.model, ready, layer));
        chips.push(language::<S>(screen, &options, ready, layer));
        chips.push(speaker_lines::<S>(options.speaker_lines, ready));
    }
    toolbar("transcription-toolbar", chips, action(state, ready))
}

/// What can be done with the WAV: a run that is there is resumed, or made
/// again, never silently replaced.
fn action<S: TranscriptionHost>(state: &S, ready: bool) -> El {
    let screen = state.transcription();
    if screen.busy() {
        return danger_button("Annulla", screen.cancellable(), handlers::cancel::<S>);
    }
    let has_wav = ready && screen.wav.is_some();
    // Confirmations run only while nothing else does, a recording included.
    let can_restart = has_wav && !state.busy();
    match screen.run_stage() {
        None => primary_button("Trascrivi", has_wav, handlers::start::<S>),
        Some(RunStage::Unfinished) => primary_button("Riprendi", ready, handlers::resume::<S>),
        Some(RunStage::Finished) => button(
            "Trascrivi di nuovo…",
            can_restart,
            handlers::request_restart::<S>,
        ),
        Some(RunStage::Unreadable { recoverable }) => primary_button(
            "Ricomincia…",
            can_restart && recoverable,
            handlers::request_restart::<S>,
        ),
    }
}

/// The WAV, with a menu that opens it or chooses another.
fn wav<S: TranscriptionHost>(state: &S, ready: bool, layer: &mut Vec<El>) -> El {
    let screen = state.transcription();
    MenuChip {
        key: "wav",
        title: "File",
        value: screen.wav.as_ref().map(name),
        placeholder: "Nessun WAV",
        heading: screen.wav.as_ref().map(|path| path.display().to_string()),
        width: 290.,
        enabled: true,
        open_menu: open_menu::<S>,
        on_open: None,
    }
    .build(screen.open_menu, wav_rows(state, ready), layer)
}

fn wav_rows<S: TranscriptionHost>(state: &S, ready: bool) -> Vec<MenuRow<S>> {
    let wav = state.transcription().wav.as_deref();
    let mut rows = Vec::new();
    if wav.is_some() {
        rows.push(MenuRow::new(
            MenuItem::new("Apri").key("open-wav"),
            wav_handlers::open_wav::<S>,
        ));
    }
    rows.push(MenuRow::new(
        MenuItem::new("Scegli WAV…")
            .key("choose-wav")
            .disabled(!ready),
        wav_handlers::choose_wav::<S>,
    ));
    if state.last_recording().is_some_and(|last| wav != Some(last)) {
        rows.push(MenuRow::new(
            MenuItem::new("Usa l'ultima registrazione")
                .key("last-recording")
                .disabled(!ready),
            wav_handlers::use_last_recording::<S>,
        ));
    }
    rows
}

fn model<S: TranscriptionHost>(
    screen: &TranscriptionScreen,
    current: TranscriptionModel,
    enabled: bool,
    layer: &mut Vec<El>,
) -> El {
    let rows = catalog_models()
        .map(|(model, _)| model_row(model, model == current, to_download(&screen.models, model)))
        .collect();
    MenuChip {
        key: "model",
        title: "Modello",
        value: Some(messages::model_name(current).into()),
        placeholder: "",
        heading: None,
        width: 130.,
        enabled,
        open_menu: open_menu::<S>,
        on_open: Some(model_handlers::refresh_models::<S>),
    }
    .build(screen.open_menu, rows, layer)
}

fn model_row<S: TranscriptionHost>(
    model: TranscriptionModel,
    current: bool,
    to_download: Option<u64>,
) -> MenuRow<S> {
    let mut item = MenuItem::new(messages::model_name(model))
        .key(format!("use-{model:?}"))
        .description(messages::model_trade(model))
        .checked(current);
    if let Some(bytes) = to_download {
        item = item.badge(messages::to_download_text(bytes));
    }
    MenuRow::new(item, move |state: &mut S, _| {
        settings_handlers::set_model(state, model)
    })
}

/// The bytes choosing `model` would download, when it is known not to be on
/// the computer.
fn to_download(known: &[ModelStatus], model: TranscriptionModel) -> Option<u64> {
    known
        .iter()
        .find(|status| status.model == model && !status.present)
        .map(|status| status.total_bytes)
}

/// The language of the speech.
fn language<S: TranscriptionHost>(
    screen: &TranscriptionScreen,
    options: &TranscriptionOptions,
    enabled: bool,
    layer: &mut Vec<El>,
) -> El {
    SelectChip {
        key: "language",
        title: "Lingua",
        options: LANGUAGES
            .iter()
            .map(|code| messages::language_name(code).to_string())
            .collect(),
        details: Vec::new(),
        current: LANGUAGES
            .iter()
            .position(|code| *code == options.language)
            .unwrap_or(0),
        width: 130.,
        enabled,
        open_menu: open_menu::<S>,
        on_open: None,
    }
    .build(
        screen.open_menu,
        |state: &mut S, index, _| settings_handlers::set_language(state, LANGUAGES[index]),
        layer,
    )
}

/// Whether the transcript starts a line wherever the speaker changes.
fn speaker_lines<S: TranscriptionHost>(on: bool, enabled: bool) -> El {
    let title = "A capo quando cambia chi parla";
    let control = switch(title, on, enabled, |state: &mut S| {
        settings_handlers::toggle_speaker_lines(state)
    });
    chip(title, rune::row().h(28.).center_y().child(control)).help(format!(
        "Ogni battuta su una riga che comincia con un trattino, senza nomi. Usa un secondo \
         modello, da scaricare la prima volta ({}).",
        messages::size_text(catalog_file(CatalogItem::Diarizer).size)
    ))
}

fn open_menu<S: TranscriptionHost>(state: &mut S) -> &mut Option<&'static str> {
    &mut state.transcription_mut().open_menu
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_model_known_to_be_missing_says_what_it_would_download() {
        use TranscriptionModel::{Cohere, CohereNano};

        let status = |model, present| ModelStatus {
            model,
            total_bytes: 528,
            present,
        };
        let known = [status(Cohere, true), status(CohereNano, false)];
        assert_eq!(to_download(&[], CohereNano), None);
        assert_eq!(to_download(&known, Cohere), None);
        assert_eq!(to_download(&known, CohereNano), Some(528));
    }
}
