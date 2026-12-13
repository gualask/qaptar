use rune::{El, ScrollSpec, Tx, col};

use super::state::State;
use crate::{
    transcription,
    ui::{
        Confirmation, UiHost,
        buttons::button,
        layout::{field, page_header, section},
    },
};

/// The maintenance screen: each module's section, then the app's own entries.
pub fn render(state: &State) -> El {
    let idle = !state.busy();
    col()
        .w_full()
        .gap(20.)
        .scroll(ScrollSpec::default())
        .child(page_header("Manutenzione"))
        .child(section(
            "Trascrizioni",
            transcription::runs_view::fields(state, idle),
        ))
        .child(section(
            "Modelli di trascrizione",
            transcription::models_view::fields::<State>(&state.transcription),
        ))
        .child(section(
            "Impostazioni",
            [field(
                "Ripristina impostazioni",
                Some("Riporta registrazione e trascrizione alle preferenze predefinite."),
                button(
                    "Ripristina…",
                    idle && state.has_preferences(),
                    request_reset_settings,
                ),
            )],
        ))
}

fn request_reset_settings(state: &mut State, _: &mut Tx) {
    state.ask(Confirmation::new(
        "Ripristinare le preferenze predefinite di registrazione e trascrizione?",
        "Ripristina",
        reset_settings,
    ));
}

fn reset_settings(state: &mut State, _: &mut Tx) {
    let recording = state.recording.reset_preferences();
    let transcription = state.transcription.reset_preferences();
    match recording.and(transcription) {
        Ok(()) => state.say("Impostazioni ripristinate."),
        Err(error) => state.fail(error),
    }
}
