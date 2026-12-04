use std::path::Path;

use qaptar_core::transcription::domain::KEEP_RECENT_RUNS;
use rune::{El, row};

use crate::{
    maintenance::{self, Action},
    state::State,
};

use super::{button, label, name, panel};

pub(super) fn render(state: &State) -> El {
    let idle = !state.transcribing() && !state.recording_active();
    if let Some(action) = &state.confirmation {
        return confirmation(action, idle);
    }

    let selected = state.run.as_ref().and_then(|path| {
        state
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
                state.profile_dir.is_some(),
                maintenance::open_runs,
            ))
            .child(button(
                "Pulisci lavori vecchi…",
                idle && state.profile_dir.is_some(),
                |state, _| {
                    state.confirmation = Some(Action::CleanRuns);
                },
            )),
    );
    if let Some(selected) = selected {
        let path = selected.run_state_path.clone();
        runs = runs
            .child(label(format!("Selezionato · {}", name(&selected.wav_path))))
            .child(button("Elimina lavoro…", idle, move |state, _| {
                state.confirmation = Some(Action::DeleteRun(path.clone().into()));
            }));
    }
    runs.child(button(
        "Rilascia modello",
        !state.transcribing(),
        maintenance::release_model,
    ))
    .child(button("Ripara WAV…", idle, maintenance::choose_wav))
    .child(button(
        "Ripristina impostazioni…",
        idle && state.settings.is_some(),
        |state, _| {
            state.confirmation = Some(Action::ResetSettings);
        },
    ))
}

pub(super) fn confirmation(action: &Action, idle: bool) -> El {
    let message = match action {
        Action::DeleteRun(_) => "Eliminare il checkpoint e il TXT di questo lavoro? Il WAV resta nella cartella di registrazione.".into(),
        Action::RestartRun(_) => "Il checkpoint e gli eventuali risultati verranno conservati nella cartella recovery. Qaptar avvierà una nuova trascrizione dallo stesso WAV.".into(),
        Action::CleanRuns => format!("Eliminare checkpoint e TXT dei lavori più vecchi e conservare gli ultimi {KEEP_RECENT_RUNS}? I WAV restano nelle cartelle di registrazione."),
        Action::RepairWav(path) => format!("Riparare l’intestazione di questo file WAV sul posto?\n{}", path.display()),
        Action::ResetSettings => "Ripristinare le preferenze predefinite di registrazione e trascrizione?".into(),
    };
    panel("Conferma operazione")
        .child(label(message).wrap())
        .child(
            row()
                .gap(8.)
                .child(button("Annulla operazione", true, |state, _| {
                    state.confirmation = None
                }))
                .child(button(
                    if matches!(action, Action::RestartRun(_)) {
                        "Archivia e trascrivi"
                    } else {
                        "Conferma operazione"
                    },
                    idle,
                    maintenance::confirm,
                )),
        )
}
