//! The chosen job: its status, its progress, then its text or its chunks.

use super::{
    ChunkPreview, Progress, RunStage, TranscriptionHost, TranscriptionScreen, handlers, messages,
    wav_handlers,
};
use crate::ui::{
    buttons::{button, quiet_button},
    layout::block,
    theme::{accent, hairline, kit},
    widgets::{Tone, caption, choice, label, status},
};
use qaptar_core::transcription::domain::{ChunkStatus, chunk_number};
use rune::{El, ScrollSpec, Shape, canvas_with, col, row};

/// The chosen job: where it is and what it is made with, how far it has gone
/// while it is not finished, then its text or its chunks.
pub(super) fn job<S: TranscriptionHost>(state: &S) -> Vec<El> {
    let screen = state.transcription();
    let mut rows = vec![block(heading(screen)).key("heading")];
    if screen.model_job.is_some() {
        rows.push(block(run_progress(screen)).key("progress"));
        return rows;
    }
    if !screen.transcribing() && screen.run.is_none() {
        rows.push(no_job(state).grow(1.));
        return rows;
    }
    if screen.transcribing() || screen.run_stage() == Some(RunStage::Unfinished) {
        rows.push(block(run_progress(screen)).key("progress"));
    }
    rows.push(block(result::<S>(screen)).key("result").grow(1.).min_h(0.));
    rows
}

/// The status, and the options of the run it is about.
fn heading(screen: &TranscriptionScreen) -> El {
    let options = screen
        .run
        .as_ref()
        .filter(|_| screen.model_job.is_none())
        .and_then(|run| run.options.as_ref())
        .map(|options| caption(messages::options_text(options)).selectable(true));
    row()
        .w_full()
        .gap(10.)
        .center_y()
        .child(status_of(screen))
        .children(options)
}

fn status_of(screen: &TranscriptionScreen) -> El {
    if screen.cancelling() {
        return status("Interruzione…", Tone::Warning);
    }
    if screen.busy() {
        return status(
            messages::progress_text(screen.progress.as_ref()),
            Tone::Busy,
        );
    }
    if screen.run_lookup.waiting() {
        return status("Lettura del file…", Tone::Busy);
    }
    match screen.run_stage() {
        None => status("Pronto", Tone::Idle),
        Some(RunStage::Unfinished) => status("Interrotta", Tone::Warning),
        Some(RunStage::Finished) => status("Completata", Tone::Success),
        Some(RunStage::Unreadable { .. }) => status("Checkpoint illeggibile", Tone::Error),
    }
}

/// What to do when no job is shown: choose a WAV, then start.
fn no_job<S: TranscriptionHost>(state: &S) -> El {
    let body = col().key("no-job").w_full().center().padding(24.).gap(14.);
    if state.transcription().wav.is_some() {
        return body.child(
            caption(
                "Premi Trascrivi: il testo comparirà qui. Un lavoro interrotto si riprende da \
                 dove si era fermato.",
            )
            .wrap(),
        );
    }
    body.child(caption("Scegli il WAV da trascrivere.").wrap())
        .child(wav_choices(state))
}

fn wav_choices<S: TranscriptionHost>(state: &S) -> El {
    let ready = state.transcription().ready();
    let choose = button("Scegli WAV…", ready, wav_handlers::choose_wav::<S>);
    let last = state.last_recording().map(|_| {
        quiet_button(
            "Usa l'ultima registrazione",
            ready,
            wav_handlers::use_last_recording::<S>,
        )
    });
    row().gap(6.).child(choose).children(last)
}

/// The text of a finished run, with what can be done with it, or the chunks.
fn result<S: TranscriptionHost>(screen: &TranscriptionScreen) -> El {
    let body = col().gap(10.).w_full().h_full();
    let Some(text) = screen
        .transcript
        .as_ref()
        .filter(|_| !screen.transcribing())
    else {
        return body.child(chunk_list(screen));
    };
    let body = body.child(choice(
        "Mostra",
        &["Testo", "Blocchi"],
        usize::from(screen.show_chunks),
        true,
        |state: &mut S, index| handlers::show_chunks(state, index == 1),
    ));
    if screen.show_chunks {
        return body.child(chunk_list(screen));
    }
    body.child(transcript(text)).child(text_actions::<S>())
}

fn transcript(text: &str) -> El {
    col()
        .key("transcript")
        .grow(1.)
        .min_h(0.)
        .w_full()
        .scroll(ScrollSpec::default())
        .child(label(text).wrap().selectable(true))
}

fn text_actions<S: TranscriptionHost>() -> El {
    row()
        .gap(6.)
        .child(button("Copia testo", true, handlers::copy::<S>))
        .child(quiet_button("Apri TXT", true, handlers::open_txt::<S>))
        .child(quiet_button(
            "Esporta TXT…",
            true,
            handlers::export_txt::<S>,
        ))
}

/// How far the job has gone, in words and, once it is known, on a bar.
fn run_progress(screen: &TranscriptionScreen) -> El {
    let (words, percent) = match &screen.progress {
        Some(Progress::Download(progress) | Progress::Scan(progress)) => (
            messages::model_progress_text(screen.progress.as_ref()),
            Some(progress.percent),
        ),
        Some(Progress::Preparing) => (messages::progress_text(screen.progress.as_ref()), None),
        Some(Progress::Chunks(progress)) => (
            messages::chunks_text(
                progress.total_chunks as usize,
                progress.done_chunks as usize,
                chunks_at(screen, ChunkStatus::Error),
            ),
            Some(progress.percent),
        ),
        None => saved_progress(screen),
    };
    let summary = col().w_full().gap(8.).child(caption(words));
    match percent {
        Some(percent) => summary.child(progress_bar(percent)),
        None => summary,
    }
}

/// How far a run had gone when its job stopped.
fn saved_progress(screen: &TranscriptionScreen) -> (String, Option<u8>) {
    let total = screen.chunks.len();
    let done = chunks_at(screen, ChunkStatus::Done);
    let failed = chunks_at(screen, ChunkStatus::Error);
    let percent = (done * 100).checked_div(total).unwrap_or(0) as u8;
    (messages::chunks_text(total, done, failed), Some(percent))
}

fn chunks_at(screen: &TranscriptionScreen, status: ChunkStatus) -> usize {
    screen
        .chunks
        .values()
        .filter(|chunk| chunk.status == status)
        .count()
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

fn chunk_list(screen: &TranscriptionScreen) -> El {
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
        rows = rows.child(chunk_row(index, chunk));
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

fn chunk_row(index: u32, chunk: &ChunkPreview) -> El {
    let message = match chunk.status {
        ChunkStatus::Pending => caption("In attesa"),
        ChunkStatus::Done if chunk.text.is_empty() => caption("Nessun parlato"),
        ChunkStatus::Done => label(&chunk.text),
        ChunkStatus::Error => label("Non riuscito").color(kit().c.danger.fg),
    };
    row()
        .key(format!("chunk-{index}"))
        .gap(10.)
        .w_full()
        .center_y()
        .child(caption(format!("{}", chunk_number(index))).w(22.))
        .child(message.wrap().selectable(true).grow(1.).min_w(0.))
}
