use std::path::{Path, PathBuf};

use rune::El;

use super::{TranscriptionHost, handlers};
use crate::ui::widgets::{button, danger_button, field, name};

/// The maintenance rows of the runs: their folder, cleaning, deleting the
/// selected one, releasing the model.
pub fn fields<S: TranscriptionHost>(state: &S, idle: bool) -> Vec<El> {
    let screen = state.transcription();
    let selected = screen.run.as_ref().and_then(|path| {
        screen
            .runs
            .iter()
            .find(|run| Path::new(&run.run_state_path) == path)
    });
    let mut rows = vec![
        field(
            "Cartella dei lavori",
            Some("Checkpoint e TXT delle trascrizioni."),
            button(
                "Apri cartella",
                screen.has_profile,
                handlers::open_runs::<S>,
            ),
        ),
        field(
            "Pulisci lavori vecchi",
            Some("Elimina checkpoint e TXT dei lavori meno recenti. I WAV restano."),
            button(
                "Pulisci…",
                idle && screen.has_profile,
                handlers::request_clean_runs::<S>,
            ),
        ),
    ];
    if let Some(selected) = selected {
        let path = PathBuf::from(&selected.run_state_path);
        let description = format!("Lavoro selezionato: {}", name(&selected.wav_path));
        rows.push(field(
            "Elimina lavoro",
            Some(&description),
            danger_button("Elimina…", idle, move |state: &mut S, _| {
                handlers::request_delete_run(state, path.clone())
            }),
        ));
    }
    rows.push(field(
        "Rilascia modello",
        Some("Libera la memoria occupata dal modello; si ricarica alla prossima trascrizione."),
        button("Rilascia", !screen.busy(), handlers::release_model::<S>),
    ));
    rows
}
