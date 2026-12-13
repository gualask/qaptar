//! The actions on the jobs kept in the profile: choose one, delete them, open
//! their folder.

use std::path::PathBuf;

use qaptar_core::shared::kernel::error::AppResult;
use qaptar_core::transcription::domain::KEEP_RECENT_RUNS;
use rune::Tx;

use super::TranscriptionHost;
use crate::ui::Confirmation;

pub fn select_run<S: TranscriptionHost>(state: &mut S, path: PathBuf) {
    let result = state.transcription_mut().select_run(path);
    state.report(result);
}

pub fn open_runs<S: TranscriptionHost>(state: &mut S, tx: &mut Tx) {
    match state.transcription().asr.prepare_runs_dir() {
        Ok(dir) => {
            let result = tx.open_path(dir);
            state.report(result);
        }
        Err(error) => state.fail(error),
    }
}

pub fn request_delete_run<S: TranscriptionHost>(state: &mut S, path: PathBuf) {
    state.ask(Confirmation::new(
        "Eliminare il checkpoint e il TXT di questo lavoro? Il WAV resta nella cartella di \
         registrazione.",
        "Elimina lavoro",
        move |state: &mut S, _| {
            let result = state.transcription().asr.delete_run(&path);
            removed(state, result.map(|()| "Lavoro eliminato.".into()));
        },
    ));
}

pub fn request_clean_runs<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    state.ask(Confirmation::new(
        format!(
            "Eliminare checkpoint e TXT dei lavori più vecchi e conservare gli ultimi \
             {KEEP_RECENT_RUNS}? I WAV restano nelle cartelle di registrazione."
        ),
        "Pulisci lavori",
        |state: &mut S, _| {
            let result = state.transcription().asr.clean_runs();
            removed(
                state,
                result.map(|count| format!("Lavori eliminati: {count}.")),
            );
        },
    ));
}

/// Reports a deletion, after updating the runs it changed.
fn removed<S: TranscriptionHost>(state: &mut S, outcome: AppResult<String>) {
    let refreshed = state.transcription_mut().refresh_after_removal();
    match (outcome, refreshed) {
        (Err(error), _) | (Ok(_), Err(error)) => state.fail(error),
        (Ok(message), Ok(())) => state.say(message),
    }
}
