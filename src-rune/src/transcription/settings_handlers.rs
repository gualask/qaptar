//! The changes to the options of new transcriptions, saved as they are made.

use qaptar_core::transcription::domain::{TranscriptionModel, TranscriptionOptions};

use super::TranscriptionHost;

pub fn set_model<S: TranscriptionHost>(state: &mut S, model: TranscriptionModel) {
    change(state, |options| options.model = model);
}

pub fn set_language<S: TranscriptionHost>(state: &mut S, language: &str) {
    change(state, |options| options.language = language.to_string());
}

pub fn toggle_speaker_lines<S: TranscriptionHost>(state: &mut S) {
    change(state, |options| {
        options.speaker_lines = !options.speaker_lines
    });
}

fn change<S: TranscriptionHost>(state: &mut S, edit: impl FnOnce(&mut TranscriptionOptions)) {
    if let Some(preferences) = state.transcription().preferences.clone() {
        let mut options = preferences.get();
        edit(&mut options);
        let result = preferences.set(options);
        state.report(result);
    }
}
