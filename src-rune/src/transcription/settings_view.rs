use qaptar_core::transcription::domain::LANGUAGES;
use rune::{El, ScrollSpec, col, row};

use super::{
    TranscriptionHost, TranscriptionScreen, messages, models_view,
    settings::{self, Draft},
};
use crate::ui::widgets::{
    SelectChip, button, field, page, page_header, primary_button, quiet_button, section,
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
            .child(section("Modello", model)),
    )
}

/// The language of the speech, for the model that cannot tell it alone.
fn language<S: TranscriptionHost>(draft: &Draft, layer: &mut Vec<El>) -> El {
    let defaults = &draft.transcription;
    let detects = defaults.model.detects_language();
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
        enabled: !detects,
        open_menu: |state: &mut S| {
            &mut state
                .transcription_mut()
                .draft
                .as_mut()
                .expect("settings editor must be open")
                .open_menu
        },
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
    let description = if detects {
        "Il modello Veloce la riconosce da solo."
    } else {
        "La lingua del parlato: il modello Accurato non la riconosce da solo."
    };
    field("Lingua", Some(description), select)
}

fn edit<S: TranscriptionHost>(state: &mut S, change: impl FnOnce(&mut Draft)) {
    if let Some(draft) = &mut state.transcription_mut().draft {
        change(draft);
    }
}
