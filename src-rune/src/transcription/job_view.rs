//! The chosen job: its progress, then its text or its chunks.

use super::{ChunkPreview, Progress, TranscriptionHost, TranscriptionScreen, handlers, messages};
use crate::ui::{
    theme::{accent, hairline, kit},
    widgets::{block, button, caption, choice, label, quiet_button},
};
use qaptar_core::transcription::domain::{ChunkStatus, chunk_number};
use rune::{El, ScrollSpec, Shape, canvas_with, col, row};

/// The chosen job: its progress, then its text or its chunks.
pub(super) fn job<S: TranscriptionHost>(screen: &TranscriptionScreen) -> Vec<El> {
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
        None => body.child(chunk_list(screen)),
    };
    rows.push(block(body).grow(1.).min_h(0.));
    rows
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
