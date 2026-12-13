use qaptar_core::transcription::domain::{CatalogItem, LANGUAGES, catalog_file};
use rune::{El, ScrollSpec, col, row};

use super::{
    TranscriptionHost, TranscriptionScreen, messages, models_view,
    settings::{self, Draft},
};
use crate::ui::{
    select_chip::SelectChip,
    widgets::{button, field, page, page_header, primary_button, quiet_button, section, switch},
};

pub fn render<S: TranscriptionHost>(
    screen: &TranscriptionScreen,
    draft: &Draft,
    layer: &mut Vec<El>,
) -> El {
    let header = page_header(
        "Impostazioni di trascrizione",
        None,
        row()
            .gap(6.)
            .child(quiet_button("Indietro", true, settings::close::<S>))
            .child(button(
                "Usa in questa sessione",
                true,
                |state: &mut S, _| settings::apply(state, false),
            ))
            .child(primary_button("Salva", true, |state: &mut S, _| {
                settings::apply(state, true)
            })),
    );
    let mut model = models_view::rows::<S>(screen, draft.transcription.model);
    model.push(language::<S>(draft, layer));
    page(
        header,
        col()
            .key("transcription-settings")
            .w_full()
            .scroll(ScrollSpec::default())
            .child(section("Modello", model))
            .child(section("Testo", vec![speaker_lines::<S>(draft)])),
    )
}

/// Whether the transcript starts a line wherever the speaker changes.
fn speaker_lines<S: TranscriptionHost>(draft: &Draft) -> El {
    // The switch is named as the field, for screen readers.
    let title = "A capo quando cambia chi parla";
    let description = format!(
        "Ogni battuta su una riga che comincia con un trattino, senza nomi. Usa un secondo \
         modello, da scaricare la prima volta ({}).",
        messages::size_text(catalog_file(CatalogItem::Diarizer).size)
    );
    field(
        title,
        Some(&description),
        switch(
            title,
            draft.transcription.speaker_lines,
            true,
            |state: &mut S| {
                edit(state, |draft| {
                    draft.transcription.speaker_lines = !draft.transcription.speaker_lines
                })
            },
        ),
    )
}

/// The language of the speech.
fn language<S: TranscriptionHost>(draft: &Draft, layer: &mut Vec<El>) -> El {
    let defaults = &draft.transcription;
    let current = LANGUAGES
        .iter()
        .position(|code| *code == defaults.language)
        .unwrap_or(0);
    let select = SelectChip {
        key: "language",
        title: "Lingua",
        options: LANGUAGES
            .iter()
            .map(|code| messages::language_name(code).to_string())
            .collect(),
        details: Vec::new(),
        current,
        width: 160.,
        enabled: true,
        open_menu: |state: &mut S| {
            &mut state
                .transcription_mut()
                .draft
                .as_mut()
                .expect("settings editor must be open")
                .open_menu
        },
        on_open: None,
    }
    .menu(
        draft.open_menu,
        |state: &mut S, index, _| {
            edit(state, |draft| {
                draft.transcription.language = LANGUAGES[index].to_string()
            })
        },
        layer,
    );
    field("Lingua", Some("La lingua del parlato."), select)
}

fn edit<S: TranscriptionHost>(state: &mut S, change: impl FnOnce(&mut Draft)) {
    if let Some(draft) = &mut state.transcription_mut().draft {
        change(draft);
    }
}
