use rune::{El, Tx};

use super::state::State;
use crate::{
    recording, transcription,
    ui::{Confirmation, UiHost, button},
};

/// The maintenance panel: each module's section, then the app's own entries.
pub fn render(state: &State) -> El {
    let idle = !state.busy();
    transcription::runs_view::section(state, idle)
        .child(recording::view::repair_button::<State>(idle))
        .child(button(
            "Ripristina impostazioni…",
            idle && state.has_preferences(),
            |state: &mut State, _| {
                state.ask(Confirmation::new(
                    "Ripristinare le preferenze predefinite di registrazione e trascrizione?",
                    "Conferma operazione",
                    reset_settings,
                ))
            },
        ))
}

fn reset_settings(state: &mut State, _: &mut Tx) {
    let recording = state.recording.reset_preferences();
    let transcription = state.transcription.reset_preferences();
    match recording.and(transcription) {
        Ok(()) => state.say("Impostazioni ripristinate."),
        Err(error) => state.fail(error),
    }
}
