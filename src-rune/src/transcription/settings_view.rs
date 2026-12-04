use qaptar_core::transcription::domain::{ParakeetEncoderBackend, ParakeetPrecisionOverride};
use rune::{El, TextEdit, TextStyle, col, oklch, row, text_input};

use super::{
    TranscriptionHost,
    settings::{self, Draft},
};
use crate::ui::{button, label, panel};

pub fn render<S: TranscriptionHost>(draft: &Draft) -> El {
    let defaults = &draft.transcription;
    let tuning = &defaults.parakeet_tdt;
    let fields = panel("Trascrizione")
        .child(label(format!("Modello · {}", defaults.model_repo_id)).wrap())
        .child(
            row()
                .gap(10.)
                .flex_wrap()
                .child(input::<S>(
                    "Thread CPU (0 = automatico)",
                    &draft.threads,
                    |d| &mut d.threads,
                ))
                .child(input::<S>("Durata blocco (s)", &draft.chunk, |d| {
                    &mut d.chunk
                }))
                .child(input::<S>("Sovrapposizione (s)", &draft.overlap, |d| {
                    &mut d.overlap
                })),
        )
        .child(
            row()
                .gap(10.)
                .flex_wrap()
                .child(input::<S>("Soglia RMS", &draft.rms, |d| &mut d.rms))
                .child(input::<S>("Soglia di picco", &draft.peak, |d| &mut d.peak)),
        )
        .child(
            row()
                .gap(8.)
                .flex_wrap()
                .child(toggle::<S>("Timestamp", defaults.return_timestamps, |d| {
                    &mut d.transcription.return_timestamps
                }))
                .child(toggle::<S>(
                    "Salta audio debole",
                    tuning.skip_low_level_enabled,
                    |d| &mut d.transcription.parakeet_tdt.skip_low_level_enabled,
                ))
                .child(toggle::<S>(
                    "Scarta sola punteggiatura",
                    tuning.drop_punct_only,
                    |d| &mut d.transcription.parakeet_tdt.drop_punct_only,
                )),
        )
        .child(encoder::<S>(draft))
        .child(precision::<S>(draft))
        .child(
            row()
                .gap(8.)
                .flex_wrap()
                .child(button(
                    "Usa in questa sessione",
                    true,
                    |state: &mut S, _| settings::apply(state, false),
                ))
                .child(button("Salva preferenze", true, |state: &mut S, _| {
                    settings::apply(state, true)
                })),
        );

    fields
}

fn input<S: TranscriptionHost>(
    title: &'static str,
    current: &TextEdit,
    field: fn(&mut Draft) -> &mut TextEdit,
) -> El {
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
            .on_edit(move |state: &mut S| {
                field(
                    state
                        .transcription_mut()
                        .draft
                        .as_mut()
                        .expect("settings editor must be open"),
                )
            }),
    )
}

fn toggle<S: TranscriptionHost>(
    title: &'static str,
    enabled: bool,
    field: fn(&mut Draft) -> &mut bool,
) -> El {
    button(
        format!("{title} · {}", if enabled { "sì" } else { "no" }),
        true,
        move |state: &mut S, _| {
            if let Some(draft) = &mut state.transcription_mut().draft {
                let value = field(draft);
                *value = !*value;
            }
        },
    )
    .key(title)
}

fn encoder<S: TranscriptionHost>(draft: &Draft) -> El {
    use ParakeetEncoderBackend::{Auto, CpuOnly};
    let mut choices = row().gap(8.).center_y().child(label("Encoder Parakeet"));
    for (mode, title) in [(Auto, "Encoder automatico"), (CpuOnly, "Solo CPU")] {
        choices = choices.child(button(
            title,
            draft.transcription.parakeet_tdt.encoder_backend != mode,
            move |state: &mut S, _| {
                if let Some(draft) = &mut state.transcription_mut().draft {
                    draft.transcription.parakeet_tdt.encoder_backend = mode;
                }
            },
        ));
    }
    choices
}

fn precision<S: TranscriptionHost>(draft: &Draft) -> El {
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
            move |state: &mut S, _| {
                if let Some(draft) = &mut state.transcription_mut().draft {
                    draft.transcription.parakeet_tdt.precision_override = mode;
                }
            },
        ));
    }
    choices
}
