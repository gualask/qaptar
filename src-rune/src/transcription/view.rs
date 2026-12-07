use std::path::PathBuf;

use super::{Progress, TranscriptionHost, TranscriptionScreen, handlers, job_view, settings};
use crate::ui::widgets::{
    Tone, block, button, caption, columns, danger_button, list_item, name, page, primary_button,
    quiet_button, section, section_fill, section_scroll, stacked_field, status, status_header,
};
use rune::{El, col, row};

/// The width of the column with the file, the model and the jobs.
const SIDE_WIDTH: f32 = 360.;

pub fn render<S: TranscriptionHost>(state: &S) -> El {
    let screen = state.transcription();
    let ready = screen.preferences.is_some() && !screen.busy();
    // The jobs keep room for a few rows even with the log open under the page.
    let side = col()
        .gap(16.)
        .child(section("File audio", [input_file(state, ready)]))
        .child(section_scroll("runs", "Lavori", [runs::<S>(screen, ready)]).min_h(150.));
    let actions = row()
        .gap(8.)
        .center_y()
        .child(button(
            "Modello…",
            screen.preferences.is_some(),
            settings::open::<S>,
        ))
        .child(primary::<S>(state, ready));
    page(
        status_header(status_of(screen), actions),
        columns(
            section_fill("Lavoro", job_view::job::<S>(screen)),
            SIDE_WIDTH,
            side,
        ),
    )
}

/// Chunks that still await a transcript, failed ones included: the run can
/// be resumed.
fn resumable(screen: &TranscriptionScreen) -> bool {
    screen
        .chunks
        .values()
        .any(|chunk| chunk.status.awaits_transcription())
}

fn primary<S: TranscriptionHost>(state: &S, ready: bool) -> El {
    let screen = state.transcription();
    if screen.busy() {
        danger_button("Annulla", !screen.cancelling(), handlers::cancel::<S>)
    } else if screen.run_needs_recovery {
        primary_button(
            "Ricomincia…",
            ready && screen.wav.is_some() && !state.busy(),
            handlers::request_restart::<S>,
        )
    } else if resumable(screen) {
        primary_button("Riprendi", ready, handlers::resume::<S>)
    } else {
        primary_button(
            "Trascrivi",
            ready && screen.wav.is_some() && screen.run.is_none(),
            handlers::start::<S>,
        )
    }
}

fn status_of(screen: &TranscriptionScreen) -> El {
    if screen.cancelling() {
        return status("Interruzione…", Tone::Warning);
    }
    if screen.busy() {
        return match &screen.progress {
            Some(Progress::Download(progress)) => status(
                format!("Download modello · {}%", progress.percent),
                Tone::Busy,
            ),
            Some(Progress::Scan(progress)) => status(
                format!("Verifica cartella · {}%", progress.percent),
                Tone::Busy,
            ),
            Some(Progress::Chunks(progress)) => {
                status(format!("In corso · {}%", progress.percent), Tone::Busy)
            }
            _ => status("Preparazione…", Tone::Busy),
        };
    }
    if screen.run_needs_recovery {
        status("Checkpoint illeggibile", Tone::Error)
    } else if screen.run.is_some() && resumable(screen) {
        status("Interrotta", Tone::Warning)
    } else if screen.transcript.is_some() {
        status("Completata", Tone::Success)
    } else {
        status("Pronto", Tone::Idle)
    }
}

fn input_file<S: TranscriptionHost>(state: &S, ready: bool) -> El {
    let screen = state.transcription();
    let (title, description) = match &screen.wav {
        Some(path) => (
            name(&path.display().to_string()),
            path.parent()
                .map_or_else(String::new, |folder| folder.display().to_string()),
        ),
        None => (
            "Nessun WAV selezionato".into(),
            "Scegli un WAV, o trascrivi l'ultima registrazione.".into(),
        ),
    };
    let mut actions =
        row()
            .gap(6.)
            .center_y()
            .child(button("Scegli WAV…", ready, handlers::choose_wav::<S>));
    if screen.wav.is_some() {
        actions = actions.child(quiet_button("Apri", true, |state: &mut S, tx| {
            if let Some(path) = &state.transcription().wav {
                let result = tx.open_path(path);
                state.report(result);
            }
        }));
    }
    let mut control = col()
        .gap(6.)
        .w_full()
        .child(
            caption(description)
                .truncate_middle()
                .w_full()
                .min_w(0.)
                .selectable(true),
        )
        .child(actions.mt(4.));
    if let Some(path) = state.last_recording()
        && screen.wav.as_deref() != Some(path)
    {
        control = control.child(quiet_button(
            "Usa l'ultima registrazione",
            ready,
            handlers::use_last_recording::<S>,
        ));
    }
    stacked_field(&title, None, control)
}

fn runs<S: TranscriptionHost>(screen: &TranscriptionScreen, ready: bool) -> El {
    if screen.runs.is_empty() {
        return block(caption("Nessun lavoro.").wrap());
    }
    let mut list = col().gap(2.).w_full();
    for run in &screen.runs {
        let path = PathBuf::from(&run.run_state_path);
        let selected = screen.run.as_ref() == Some(&path);
        let detail = if selected && screen.transcribing() {
            "in corso".to_string()
        } else if run.done_chunks == run.total_chunks {
            "completato".to_string()
        } else {
            format!("{}/{} blocchi", run.done_chunks, run.total_chunks)
        };
        list = list.child(list_item(
            format!("run-{}", name(&run.run_state_path)),
            name(&run.wav_path),
            Some(detail),
            selected,
            ready,
            move |state: &mut S, _| handlers::select_run(state, path.clone()),
        ));
    }
    col().w_full().padding(6.).child(list)
}
