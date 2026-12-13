//! The jobs kept in the profile: their list, and their maintenance.

use std::path::PathBuf;

use qaptar_core::transcription::domain::{RunStep, TranscriptionRunListItem};
use rune::{El, col, row};

use super::{TranscriptionHost, TranscriptionScreen, messages, runs_handlers};
use crate::ui::{
    buttons::{button, delete_button},
    layout::{block, field},
    widgets::{caption, list_item, name},
};

/// The jobs, newest first; the chosen one can be deleted.
pub fn list<S: TranscriptionHost>(screen: &TranscriptionScreen) -> El {
    if screen.runs.is_empty() {
        return block(caption("Nessun lavoro.").wrap());
    }
    let mut list = col().gap(2.).w_full();
    for run in &screen.runs {
        let path = PathBuf::from(&run.run_state_path);
        let selected = screen.run_path() == Some(&path);
        list = list.child(item::<S>(screen, run, path, selected));
    }
    col().w_full().padding(6.).child(list)
}

fn item<S: TranscriptionHost>(
    screen: &TranscriptionScreen,
    run: &TranscriptionRunListItem,
    path: PathBuf,
    selected: bool,
) -> El {
    let ready = screen.ready();
    let key = format!("run-{}", name(&run.run_state_path));
    let target = path.clone();
    let choice = list_item(
        key.clone(),
        name(&run.wav_path),
        Some(detail(screen, run, selected)),
        selected,
        ready,
        move |state: &mut S, _| runs_handlers::select_run(state, target.clone()),
    );
    let mut line = row()
        .key(format!("{key}-line"))
        .w_full()
        .gap(4.)
        .center_y()
        .child(choice.grow(1.).min_w(0.));
    if selected {
        line = line.child(delete_button(
            "Elimina lavoro",
            ready,
            move |state: &mut S, _| runs_handlers::request_delete_run(state, path.clone()),
        ));
    }
    line
}

/// Where a run of the list is and what it is made with. The running job says
/// what it makes its run with: the list may still hold the one it replaces.
fn detail(screen: &TranscriptionScreen, run: &TranscriptionRunListItem, selected: bool) -> String {
    let job = screen
        .run
        .as_ref()
        .filter(|_| selected && screen.transcribing());
    let options = job
        .and_then(|job| job.options.as_ref())
        .unwrap_or(&run.options);
    let progress = match run.next_step {
        _ if job.is_some() => "In corso".to_string(),
        None => "Completato".to_string(),
        Some(RunStep::Speakers) => "Parlanti da riconoscere".to_string(),
        Some(RunStep::Chunks) => format!("{}/{} blocchi", run.done_chunks, run.total_chunks),
    };
    format!("{progress} · {}", messages::options_text(options))
}

/// The maintenance rows of the runs: their folder and cleaning.
pub fn fields<S: TranscriptionHost>(state: &S, idle: bool) -> Vec<El> {
    let has_profile = state.transcription().has_profile;
    vec![
        field(
            "Cartella dei lavori",
            Some("Checkpoint e TXT delle trascrizioni."),
            button("Apri cartella", has_profile, runs_handlers::open_runs::<S>),
        ),
        field(
            "Pulisci lavori vecchi",
            Some("Elimina checkpoint e TXT dei lavori meno recenti. I WAV restano."),
            button(
                "Pulisci…",
                idle && has_profile,
                runs_handlers::request_clean_runs::<S>,
            ),
        ),
    ]
}
