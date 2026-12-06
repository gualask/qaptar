use qaptar_core::transcription::{
    application::preferences::{
        CHUNK_LEN_RANGE_S, MAX_CPU_THREADS, OVERLAP_RANGE_S, PEAK_THRESHOLD_RANGE,
        RMS_THRESHOLD_RANGE,
    },
    domain::ParakeetEncoderBackend,
};
use rune::{El, ScrollSpec, TextEdit, TextStyle, col, row, text_input};

use super::{
    TranscriptionHost, TranscriptionScreen, models_view,
    settings::{self, Draft},
};
use crate::ui::{
    theme::{ink, kit},
    widgets::{
        button, choice, field, page, page_header, primary_button, quiet_button, section,
        stacked_field, switch,
    },
};

const ENCODERS: [ParakeetEncoderBackend; 2] = [
    ParakeetEncoderBackend::Auto,
    ParakeetEncoderBackend::CpuOnly,
];
pub fn render<S: TranscriptionHost>(screen: &TranscriptionScreen, draft: &Draft) -> El {
    let defaults = &draft.transcription;
    let tuning = &defaults.parakeet_tdt;
    let filters = &defaults.filters;
    let encoder = ENCODERS
        .iter()
        .position(|mode| *mode == tuning.encoder_backend)
        .unwrap_or(0);
    let range =
        |range: std::ops::RangeInclusive<f32>| format!("da {} a {}", range.start(), range.end());
    let header = page_header(
        "Impostazioni di trascrizione",
        None,
        row()
            .gap(6.)
            .child(quiet_button("Indietro", true, settings::close::<S>))
            .child(button(
                "Usa in questa sessione",
                true,
                |state: &mut S, _| settings::apply(state, false),
            ))
            .child(primary_button("Salva", true, |state: &mut S, _| {
                settings::apply(state, true)
            })),
    );
    let mut model = vec![field("Parakeet TDT", Some(&defaults.model_repo_id), col())];
    model.extend(models_view::rows::<S>(screen, tuning.precision_override));
    let left = col()
        .gap(16.)
        .child(section("Modello", model))
        .child(section(
            "Esecuzione",
            [
                stacked_field(
                    "Encoder",
                    Some("Automatico usa la GPU quando è disponibile."),
                    choice(
                        "Encoder",
                        &["Automatico", "Solo CPU"],
                        encoder,
                        true,
                        |state: &mut S, index| {
                            edit(state, |draft| {
                                draft.transcription.parakeet_tdt.encoder_backend = ENCODERS[index]
                            })
                        },
                    ),
                ),
                field(
                    "Thread CPU",
                    Some(&format!("0 sceglie da solo; al massimo {MAX_CPU_THREADS}.")),
                    input::<S>("Thread CPU", &draft.threads, |d| &mut d.threads),
                ),
            ],
        ))
        .child(section(
            "Blocchi",
            [
                field(
                    "Durata del blocco",
                    Some(&format!("Secondi, {}.", range(CHUNK_LEN_RANGE_S))),
                    input::<S>("Durata del blocco", &draft.chunk, |d| &mut d.chunk),
                ),
                field(
                    "Sovrapposizione",
                    Some(&format!(
                        "Secondi, {}; minore della durata del blocco.",
                        range(OVERLAP_RANGE_S)
                    )),
                    input::<S>("Sovrapposizione", &draft.overlap, |d| &mut d.overlap),
                ),
            ],
        ));
    let right = col()
        .gap(16.)
        .child(section(
            "Filtri",
            [
                field(
                    "Salta audio debole",
                    Some("Non trascrive i blocchi sotto le soglie: silenzio o rumore di fondo."),
                    switch(
                        "Salta audio debole",
                        filters.skip_low_level.enabled,
                        true,
                        |state: &mut S| {
                            edit(state, |draft| {
                                let skip = &mut draft.transcription.filters.skip_low_level;
                                skip.enabled = !skip.enabled
                            })
                        },
                    ),
                ),
                field(
                    "Soglia RMS",
                    Some(&format!("Livello medio, {}.", range(RMS_THRESHOLD_RANGE))),
                    input::<S>("Soglia RMS", &draft.rms, |d| &mut d.rms),
                ),
                field(
                    "Soglia di picco",
                    Some(&format!(
                        "Livello massimo, {}.",
                        range(PEAK_THRESHOLD_RANGE)
                    )),
                    input::<S>("Soglia di picco", &draft.peak, |d| &mut d.peak),
                ),
                field(
                    "Scarta sola punteggiatura",
                    Some("Ignora i blocchi il cui testo è solo punteggiatura."),
                    switch(
                        "Scarta sola punteggiatura",
                        filters.drop_punct_only,
                        true,
                        |state: &mut S| {
                            edit(state, |draft| {
                                let filters = &mut draft.transcription.filters;
                                filters.drop_punct_only = !filters.drop_punct_only
                            })
                        },
                    ),
                ),
            ],
        ))
        .child(section(
            "Risultato",
            [field(
                "Timestamp",
                Some("Unisce i blocchi con i tempi delle parole invece che confrontando il testo."),
                switch(
                    "Timestamp",
                    defaults.return_timestamps,
                    true,
                    |state: &mut S| {
                        edit(state, |draft| {
                            draft.transcription.return_timestamps =
                                !draft.transcription.return_timestamps
                        })
                    },
                ),
            )],
        ));
    page(
        header,
        col()
            .key("transcription-settings")
            .w_full()
            .scroll(ScrollSpec::default())
            .child(
                row()
                    .w_full()
                    .gap(16.)
                    .child(left.w(0.).grow(1.).min_w(0.))
                    .child(right.w(0.).grow(1.).min_w(0.)),
            ),
    )
}

fn edit<S: TranscriptionHost>(state: &mut S, change: impl FnOnce(&mut Draft)) {
    if let Some(draft) = &mut state.transcription_mut().draft {
        change(draft);
    }
}

fn input<S: TranscriptionHost>(
    title: &'static str,
    current: &TextEdit,
    field: fn(&mut Draft) -> &mut TextEdit,
) -> El {
    let k = kit();
    text_input(current, TextStyle::new(13., 450.))
        .key(title)
        .label(title)
        .single_line()
        .w(96.)
        .px(10.)
        .py(6.)
        .radius(k.radius.md)
        .fill(k.c.layer_02)
        .border(1., k.c.border_base)
        .color(ink())
        .on_edit(move |state: &mut S| {
            field(
                state
                    .transcription_mut()
                    .draft
                    .as_mut()
                    .expect("settings editor must be open"),
            )
        })
}
