use std::path::PathBuf;

use super::{Progress, TranscriptionHost, TranscriptionScreen, handlers, messages, settings};
use crate::ui::{
    theme::{accent, hairline, kit},
    widgets::{
        Tone, block, button, caption, choice, columns, danger_button, label, list_item, name, page,
        primary_button, quiet_button, section, section_fill, section_scroll, stacked_field, status,
        status_header,
    },
};
use qaptar_core::transcription::domain::ChunkStatus;
use rune::{El, ScrollSpec, Shape, canvas_with, col, row};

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
            section_fill("Lavoro", job::<S>(screen, ready)),
            SIDE_WIDTH,
            side,
        ),
    )
}

/// The chosen job: its progress, then its text or its chunks.
fn job<S: TranscriptionHost>(screen: &TranscriptionScreen, ready: bool) -> Vec<El> {
    if screen.model_job.is_some() {
        return vec![block(run_progress(screen))];
    }
    if !screen.transcribing() && screen.run.is_none() {
        return vec![
            col()
                .key("no-job")
                .w_full()
                .grow(1.)
                .center()
                .padding(24.)
                .child(
                    caption(
                        "Scegli un WAV e premi Trascrivi: il testo comparirà qui. \
                         Un lavoro interrotto si riprende da dove si era fermato.",
                    )
                    .wrap(),
                ),
        ];
    }
    let mut rows = vec![block(run_progress(screen))];
    let transcript = screen
        .transcript
        .as_ref()
        .filter(|_| !screen.transcribing() && !screen.show_chunks);
    let mut body = col().gap(10.).w_full().h_full();
    if screen.transcript.is_some() && !screen.transcribing() {
        body = body.child(choice(
            "Mostra",
            &["Testo", "Blocchi"],
            usize::from(screen.show_chunks),
            true,
            |state: &mut S, index| handlers::show_chunks(state, index == 1),
        ));
    }
    body = match transcript {
        Some(transcript) => body
            .child(
                col()
                    .key("transcript")
                    .grow(1.)
                    .min_h(0.)
                    .w_full()
                    .scroll(ScrollSpec::default())
                    .child(label(transcript).wrap().selectable(true)),
            )
            .child(
                row()
                    .gap(6.)
                    .child(button("Copia testo", true, handlers::copy::<S>))
                    .child(quiet_button("Apri TXT", true, handlers::open_txt::<S>))
                    .child(quiet_button(
                        "Esporta TXT…",
                        true,
                        handlers::export_txt::<S>,
                    )),
            ),
        None => body.child(chunk_list::<S>(screen, ready)),
    };
    rows.push(block(body).grow(1.).min_h(0.));
    rows
}

/// Chunks that still wait for a result: the run can be resumed.
fn resumable(screen: &TranscriptionScreen) -> bool {
    screen
        .chunks
        .values()
        .any(|chunk| chunk.status != ChunkStatus::Done)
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

fn run_progress(screen: &TranscriptionScreen) -> El {
    let count = |status: ChunkStatus| {
        screen
            .chunks
            .values()
            .filter(|chunk| chunk.status == status)
            .count()
    };
    let (done, errors) = (count(ChunkStatus::Done), count(ChunkStatus::Error));
    let (total, done, percent) = match &screen.progress {
        Some(Progress::Chunks(progress)) => (
            progress.total_chunks as usize,
            progress.done_chunks as usize,
            progress.percent,
        ),
        _ => {
            let total = screen.chunks.len();
            let percent = (done * 100).checked_div(total).unwrap_or(0) as u8;
            (total, done, percent)
        }
    };
    let summary = col().w_full().gap(8.);
    match &screen.progress {
        Some(Progress::Download(progress)) => {
            return summary
                .child(caption(messages::download_progress_text(progress)))
                .child(progress_bar(progress.percent));
        }
        Some(Progress::Scan(progress)) => {
            return summary
                .child(caption(messages::scan_progress_text(progress)))
                .child(progress_bar(progress.percent));
        }
        _ => {}
    }
    if total == 0 || matches!(screen.progress, Some(Progress::Preparing)) {
        return summary.child(caption("Preparazione…"));
    }
    let pending = total.saturating_sub(done + errors);
    let mut words = format!("{done} di {total} blocchi completati");
    if pending > 0 {
        words.push_str(&format!(" · {pending} in attesa"));
    }
    if errors > 0 {
        words.push_str(&format!(" · {errors} con errori"));
    }
    summary.child(caption(words)).child(progress_bar(percent))
}

fn progress_bar(percent: u8) -> El {
    canvas_with(move |[width, height], _| {
        let y = height / 2.;
        let mut shape = Shape::new().stroke([[3., y], [width - 3., y]], 6., hairline());
        if percent > 0 {
            let end = 3. + (width - 6.) * f32::from(percent) / 100.;
            shape = shape.stroke([[3., y], [end, y]], 6., accent());
        }
        shape
    })
    .key("transcription-progress")
    .role("progressbar")
    .label(format!("Avanzamento {percent}%"))
    .w_full()
    .h(10.)
}

fn chunk_list<S: TranscriptionHost>(screen: &TranscriptionScreen, ready: bool) -> El {
    let mut rows = col().gap(10.).w_full();
    let mut chunks = screen.chunks.iter();
    while let Some((&index, chunk)) = if screen.transcribing() {
        chunks.next_back()
    } else {
        chunks.next()
    } {
        if screen.transcribing() && chunk.status == ChunkStatus::Pending {
            continue;
        }
        let message = match chunk.status {
            ChunkStatus::Pending => caption("In attesa"),
            ChunkStatus::Done if chunk.text.is_empty() => caption("Nessun parlato"),
            ChunkStatus::Done => label(&chunk.text),
            ChunkStatus::Error => {
                label(chunk.error.as_deref().unwrap_or("Errore")).color(kit().c.danger.fg)
            }
        };
        let mut item = row()
            .key(format!("chunk-{index}"))
            .gap(10.)
            .w_full()
            .center_y()
            .child(caption(format!("{}", index + 1)).w(22.))
            .child(message.wrap().selectable(true).grow(1.).min_w(0.));
        if ready {
            item = item.child(quiet_button("Rifai", true, move |state: &mut S, _| {
                handlers::redo(state, index)
            }));
        }
        rows = rows.child(item);
    }
    col()
        .key(if screen.transcribing() {
            "live-chunks"
        } else {
            "chunks"
        })
        .grow(1.)
        .min_h(0.)
        .w_full()
        .scroll(ScrollSpec::default())
        .child(rows)
}
