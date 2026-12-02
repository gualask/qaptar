use qaptar_core::features::transcription::domain::{
    ParakeetEncoderBackend, ParakeetPrecisionOverride,
};
use rune::{El, TextEdit, TextStyle, col, oklch, row, text_input};

use crate::{
    settings::{self, Draft},
    state::State,
};

use super::{button, label, panel};

pub(super) fn render(draft: &Draft) -> El {
    let defaults = &draft.transcription;
    let tuning = &defaults.parakeet_tdt;
    let fields = panel("Trascrizione")
        .child(label(format!("Modello · {}", defaults.model_repo_id)).wrap())
        .child(
            row()
                .gap(10.)
                .flex_wrap()
                .child(input("Thread CPU (0 = automatico)", &draft.threads, |d| {
                    &mut d.threads
                }))
                .child(input("Durata blocco (s)", &draft.chunk, |d| &mut d.chunk))
                .child(input("Sovrapposizione (s)", &draft.overlap, |d| {
                    &mut d.overlap
                })),
        )
        .child(
            row()
                .gap(10.)
                .flex_wrap()
                .child(input("Soglia RMS", &draft.rms, |d| &mut d.rms))
                .child(input("Soglia di picco", &draft.peak, |d| &mut d.peak)),
        )
        .child(
            row()
                .gap(8.)
                .flex_wrap()
                .child(toggle("Timestamp", defaults.return_timestamps, |d| {
                    &mut d.transcription.return_timestamps
                }))
                .child(toggle(
                    "Salta audio debole",
                    tuning.skip_low_level_enabled,
                    |d| &mut d.transcription.parakeet_tdt.skip_low_level_enabled,
                ))
                .child(toggle(
                    "Scarta sola punteggiatura",
                    tuning.drop_punct_only,
                    |d| &mut d.transcription.parakeet_tdt.drop_punct_only,
                )),
        )
        .child(encoder(draft))
        .child(precision(draft))
        .child(
            row()
                .gap(8.)
                .flex_wrap()
                .child(button("Usa in questa sessione", true, |state, _| {
                    settings::apply_transcription(state, false)
                }))
                .child(button("Salva preferenze", true, |state, _| {
                    settings::apply_transcription(state, true)
                })),
        );

    fields
}

fn input(title: &'static str, current: &TextEdit, field: fn(&mut Draft) -> &mut TextEdit) -> El {
    col().gap(5.).child(label(title)).child(
        text_input(current, TextStyle::new(14., 450.))
            .key(title)
            .label(title)
            .single_line()
            .w(145.)
            .padding(8.)
            .radius(6.)
            .fill(oklch(0.33, 0.02, 255.))
            .color(oklch(0.96, 0.01, 255.))
            .on_edit(move |state: &mut State| {
                field(
                    state
                        .settings_draft
                        .as_mut()
                        .expect("settings editor must be open"),
                )
            }),
    )
}

fn toggle(title: &'static str, enabled: bool, field: fn(&mut Draft) -> &mut bool) -> El {
    button(
        format!("{title} · {}", if enabled { "sì" } else { "no" }),
        true,
        move |state, _| {
            if let Some(draft) = &mut state.settings_draft {
                let value = field(draft);
                *value = !*value;
            }
        },
    )
    .key(title)
}

fn encoder(draft: &Draft) -> El {
    use ParakeetEncoderBackend::{Auto, CpuOnly};
    let mut choices = row().gap(8.).center_y().child(label("Encoder Parakeet"));
    for (mode, title) in [(Auto, "Encoder automatico"), (CpuOnly, "Solo CPU")] {
        choices = choices.child(button(
            title,
            draft.transcription.parakeet_tdt.encoder_backend != mode,
            move |state, _| {
                if let Some(draft) = &mut state.settings_draft {
                    draft.transcription.parakeet_tdt.encoder_backend = mode;
                }
            },
        ));
    }
    choices
}

fn precision(draft: &Draft) -> El {
    use ParakeetPrecisionOverride::{Auto, Balanced, Quality};
    let mut choices = row().gap(8.).center_y().child(label("Precisione Parakeet"));
    for (mode, title) in [
        (Auto, "Precisione automatica"),
        (Quality, "Qualità FP32"),
        (Balanced, "Bilanciata INT8"),
    ] {
        choices = choices.child(button(
            title,
            draft.transcription.parakeet_tdt.precision_override != mode,
            move |state, _| {
                if let Some(draft) = &mut state.settings_draft {
                    draft.transcription.parakeet_tdt.precision_override = mode;
                }
            },
        ));
    }
    choices
}
