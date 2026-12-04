use std::path::{Path, PathBuf};

use rune::{El, row};

use super::{TranscriptionHost, handlers};
use crate::ui::{button, label, name, panel};

/// The maintenance section of the runs: their folder, cleaning, deleting the
/// selected one, releasing the model.
pub fn section<S: TranscriptionHost>(state: &S, idle: bool) -> El {
    let screen = state.transcription();
    let selected = screen.run.as_ref().and_then(|path| {
        screen
            .runs
            .iter()
            .find(|run| Path::new(&run.run_state_path) == path)
    });
    let mut runs = panel("Lavori di trascrizione").child(
        row()
            .gap(8.)
            .flex_wrap()
            .child(button(
                "Apri cartella lavori",
                screen.has_profile,
                handlers::open_runs::<S>,
            ))
            .child(button(
                "Pulisci lavori vecchi…",
                idle && screen.has_profile,
                handlers::request_clean_runs::<S>,
            )),
    );
    if let Some(selected) = selected {
        let path = PathBuf::from(&selected.run_state_path);
        runs = runs
            .child(label(format!("Selezionato · {}", name(&selected.wav_path))))
            .child(button(
                "Elimina lavoro…",
                idle,
                move |state: &mut S, _| handlers::request_delete_run(state, path.clone()),
            ));
    }
    runs.child(button(
        "Rilascia modello",
        !screen.transcribing(),
        handlers::release_model::<S>,
    ))
}
