use qaptar_core::transcription::domain::TranscriptionOptions;
use rune::Tx;

use super::{TranscriptionHost, model_handlers};
use crate::ui::errors::UserText;

pub struct Draft {
    pub transcription: TranscriptionOptions,
    /// The key of the open menu, while the settings are open.
    pub open_menu: Option<&'static str>,
}

pub fn open<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    let screen = state.transcription_mut();
    if screen.preferences.is_none() {
        return;
    }
    if let Some(transcription) = screen.defaults() {
        screen.draft = Some(Draft {
            transcription,
            open_menu: None,
        });
        *state.confirmation_mut() = None;
        *state.message_mut() = None;
        model_handlers::refresh_models(state);
    }
}

/// Leaves the settings without applying the draft.
pub fn close<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    state.transcription_mut().draft = None;
}

/// Applies the draft to this session's new runs, or saves it.
pub fn apply<S: TranscriptionHost>(state: &mut S, save: bool) {
    let screen = state.transcription_mut();
    let (Some(draft), Some(preferences)) = (&screen.draft, screen.preferences.clone()) else {
        return;
    };
    let options = draft.transcription.clone();
    let result = if save {
        preferences.set(options).map(|()| {
            screen.session_defaults = None;
        })
    } else {
        screen.session_defaults = Some(options);
        Ok(())
    };
    state.say(match result {
        Ok(()) if save => "Preferenze di trascrizione salvate.".into(),
        Ok(()) => "Opzioni applicate alle nuove trascrizioni di questa sessione.".into(),
        Err(error) => error.user_text(),
    });
}
