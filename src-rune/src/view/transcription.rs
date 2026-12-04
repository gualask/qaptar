use std::path::PathBuf;

use super::{
    accent, action, button, card, heading, label, maintenance, muted, name, outline, panel,
};
use crate::{
    maintenance::Action,
    state::State,
    transcription::{self, Progress},
};
use qaptar_core::transcription::domain::ChunkStatus;
use rune::{El, ScrollSpec, Shape, canvas_with, col, row};

pub(super) fn sidebar(state: &State) -> El {
    let defaults = state.session_transcription.clone().or_else(|| {
        state
            .settings
            .as_ref()
            .map(|settings| settings.transcription.get())
    });
    let mut section = col()
        .gap(10.)
        .w_full()
        .child(muted("Modello"))
        .child(label("Parakeet TDT"))
        .child(muted("Trascrizione locale"));
    if let Some(defaults) = defaults {
        section = section.child(
            muted(format!(
                "Blocchi da {} s · overlap {} s",
                defaults.chunk_len_s, defaults.overlap_s
            ))
            .wrap(),
        );
    }
    section.child(button(
        "Impostazioni avanzate",
        state.settings.is_some() && !state.show_settings,
        crate::settings::open,
    ))
}

pub(super) fn render(state: &State) -> El {
    let ready = state.settings.is_some() && !state.transcribing();
    if let Some(action @ Action::RestartRun(_)) = &state.confirmation {
        return maintenance::confirmation(action, ready && !state.recording_active());
    }
    let resumable = state
        .chunks
        .values()
        .any(|chunk| chunk.status != ChunkStatus::Done);
    let primary = if state.transcribing() {
        action("Annulla", !state.cancelling(), true, transcription::cancel)
    } else if state.run_needs_recovery {
        action(
            "Ricomincia…",
            ready && state.wav.is_some() && !state.recording_active(),
            true,
            transcription::request_restart,
        )
    } else if resumable {
        action("Riprendi", ready, true, transcription::resume)
    } else {
        action(
            "Trascrivi",
            ready && state.wav.is_some() && state.run.is_none(),
            true,
            transcription::start,
        )
    };
    let mut body = col()
        .gap(14.)
        .w_full()
        .child(
            row()
                .gap(12.)
                .center_y()
                .child(heading("Trascrizione").grow(1.))
                .child(primary),
        )
        .child(input_file(state, ready))
        .child(run_panel(state, ready));
    if let Some(transcript) = &state.transcript {
        body = body.child(
            panel("Risultato")
                .child(
                    row()
                        .gap(6.)
                        .flex_wrap()
                        .child(button("Copia testo", true, transcription::copy))
                        .child(button("Apri TXT", true, transcription::open_txt))
                        .child(button("Esporta TXT…", true, transcription::export_txt)),
                )
                .child(
                    col()
                        .key("transcript")
                        .h(180.)
                        .w_full()
                        .scroll(ScrollSpec::default())
                        .child(label(transcript).wrap().selectable(true)),
                ),
        );
    }
    body
}

fn input_file(state: &State, ready: bool) -> El {
    let path = state.wav.as_ref().map(|path| path.display().to_string());
    let mut actions =
        row()
            .gap(6.)
            .flex_wrap()
            .child(button("Scegli WAV…", ready, transcription::choose_wav));
    if state.wav.is_some() {
        actions = actions.child(button("Apri WAV", true, |state, tx| {
            if let Some(path) = &state.wav {
                let result = tx.open_path(path);
                state.report(result);
            }
        }));
    }
    if let Some(path) = &state.last_recording
        && state.wav.as_ref() != Some(path)
    {
        actions = actions.child(button("Usa ultima registrazione", ready, |state, _| {
            if let Some(path) = state.last_recording.clone() {
                state.select_wav(path);
            }
        }));
    }
    card()
        .child(muted(path.unwrap_or_else(|| "Nessun WAV selezionato".into())).wrap())
        .child(actions)
}

fn run_panel(state: &State, ready: bool) -> El {
    let mut top = panel("Lavori di trascrizione");
    if !state.runs.is_empty() {
        let mut runs = col().gap(4.);
        for run in &state.runs {
            let path = PathBuf::from(&run.run_state_path);
            let selected = state.run.as_ref() == Some(&path);
            let filename = name(&run.wav_path);
            let title = if selected && state.transcribing() {
                format!("{filename} · In corso")
            } else {
                format!("{filename} · {}/{}", run.done_chunks, run.total_chunks)
            };
            runs = runs.child(
                action(title, ready, selected, move |state, _| {
                    state.select_run(path.clone());
                })
                .key(format!("run-{}", name(&run.run_state_path)))
                .w_full(),
            );
        }
        let height = (state.runs.len().min(3) as f32 * 38.).min(114.);
        top = top.child(
            col()
                .key("runs")
                .h(height)
                .w_full()
                .scroll(ScrollSpec::default())
                .child(runs),
        );
    }
    if state.transcribing() || state.run.is_some() {
        top = top.child(run_progress(state));
    } else if state.runs.is_empty() {
        top = top.child(muted("I lavori salvati compariranno qui."));
    }
    if !state.chunks.is_empty() {
        if state.transcribing() {
            top = top.child(chunk_list(state, ready));
        } else {
            top = top.child(button(
                if state.show_chunks {
                    "Nascondi blocchi"
                } else {
                    "Mostra blocchi"
                },
                true,
                |state, _| {
                    state.show_chunks = !state.show_chunks;
                },
            ));
            if state.show_chunks {
                top = top.child(chunk_list(state, ready));
            }
        }
    }
    top
}

fn run_progress(state: &State) -> El {
    let done = state
        .chunks
        .values()
        .filter(|chunk| chunk.status == ChunkStatus::Done)
        .count();
    let errors = state
        .chunks
        .values()
        .filter(|chunk| chunk.status == ChunkStatus::Error)
        .count();
    let (total, done, percent) = match &state.progress {
        Some(Progress::Chunks(progress)) => (
            progress.total_chunks as usize,
            progress.done_chunks as usize,
            progress.percent,
        ),
        _ => {
            let total = state.chunks.len();
            (
                total,
                done,
                if total == 0 {
                    0
                } else {
                    (done * 100 / total) as u8
                },
            )
        }
    };
    let mut summary = col().w_full().gap(6.);
    if state.cancelling() {
        summary = summary.child(label("Interruzione in corso…"));
    } else {
        match &state.progress {
            Some(Progress::Preparing) => summary = summary.child(label("Preparazione…")),
            Some(Progress::Download(progress)) => {
                return summary
                    .child(label(format!("Download modello · {}%", progress.percent)))
                    .child(progress_bar(progress.percent));
            }
            _ => {}
        }
    }
    if total > 0 && !matches!(state.progress, Some(Progress::Preparing)) {
        let pending = total.saturating_sub(done + errors);
        summary = summary
            .child(muted(format!(
                "{done}/{total} completati · {pending} in attesa · {errors} errori"
            )))
            .child(progress_bar(percent));
    }
    summary
}

fn progress_bar(percent: u8) -> El {
    canvas_with(move |[width, height], _| {
        let y = height / 2.;
        let mut shape = Shape::new().stroke([[2., y], [width - 2., y]], 4., outline());
        if percent > 0 {
            shape = shape.stroke(
                [[2., y], [2. + (width - 4.) * f32::from(percent) / 100., y]],
                4.,
                accent(),
            );
        }
        shape
    })
    .key("transcription-progress")
    .label(format!("Avanzamento {percent}%"))
    .w_full()
    .h(8.)
}

fn chunk_list(state: &State, ready: bool) -> El {
    let mut rows = col().gap(8.);
    let mut chunks = state.chunks.iter();
    while let Some((&index, chunk)) = if state.transcribing() {
        chunks.next_back()
    } else {
        chunks.next()
    } {
        if state.transcribing() && chunk.status == ChunkStatus::Pending {
            continue;
        }
        let mut item = row()
            .gap(8.)
            .center_y()
            .child(muted(format!("Blocco {}", index + 1)));
        let message = match chunk.status {
            ChunkStatus::Pending => "In attesa",
            ChunkStatus::Done if chunk.text.is_empty() => "Completato",
            ChunkStatus::Done => &chunk.text,
            ChunkStatus::Error => chunk.error.as_deref().unwrap_or("Errore"),
        };
        item = item.child(label(message).wrap().selectable(true).grow(1.));
        if ready {
            item = item.child(
                button("Rifai", true, move |state, _| {
                    transcription::redo(state, index)
                })
                .key(format!("redo-{index}")),
            );
        }
        rows = rows.child(item);
    }
    col()
        .key(if state.transcribing() {
            "live-chunks"
        } else {
            "chunks"
        })
        .h(156.)
        .w_full()
        .scroll(ScrollSpec::default())
        .child(rows)
}
