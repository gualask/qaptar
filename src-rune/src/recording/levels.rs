//! Who is speaking and how loud: the history of the last 30 seconds and a
//! meter per channel, as a mixer shows them.

use rune::{Color, El, Shape, TextStyle, canvas_with, col, el, oklch, row, text};
use rune_kit::Slider;

use super::{
    RecordingHost, RecordingScreen,
    live::{HISTORY_MS, History, PeakHold},
    settings_handlers,
};
use crate::ui::{
    theme::{self, hairline, ink, ink_faint, kit},
    widgets::{caption, label},
};
use qaptar_core::recording::{RecordingState, domain::LevelMeterSample};

/// The system in Qaptar's colour, the microphone in cyan; green, yellow and
/// red stay for what the meters tell.
fn channel_color(channel: usize) -> Color {
    if channel == 0 {
        oklch(0.68, 0.17, 277.)
    } else {
        oklch(0.8, 0.12, 210.)
    }
}

/// A level in dBFS on the meters' scale, from -60 dBFS to 0.
fn proportion(dbfs: f32) -> f32 {
    ((dbfs + 60.) / 60.).clamp(0., 1.)
}

/// A panel: a card that turns red around its edge while `live`.
fn panel(content: El, live: bool) -> El {
    let k = kit();
    let card = col()
        .padding(16.)
        .gap(10.)
        .radius(k.radius.lg)
        .fill(theme::surface());
    if live {
        card.border(2., theme::recording()).child(content)
    } else {
        card.border(1., hairline()).child(content)
    }
}

/// Who spoke over the last 30 seconds, with the capture's status and time.
pub fn history(screen: &RecordingScreen, status: El, elapsed: String) -> El {
    let live = matches!(screen.state, RecordingState::Recording { .. });
    let legend = |channel: usize, title: &'static str| {
        row()
            .gap(6.)
            .center_y()
            .child(
                el().size(9., 9.)
                    .radius(2.)
                    .fill(channel_color(channel))
                    .a11y_hidden(),
            )
            .child(caption(title))
    };
    let header = row()
        .w_full()
        .gap(14.)
        .center_y()
        .child(label("Chi parla"))
        .child(legend(0, "Sistema"))
        .child(legend(1, "Microfono"))
        .child(el().grow(1.))
        .child(status)
        .child(
            text(elapsed)
                .font(TextStyle::new(22., 650.).features("'tnum' 1"))
                .color(if screen.active() { ink() } else { ink_faint() })
                .label("Durata"),
        );
    let chart = if screen.live.history.is_empty() {
        col()
            .key("level-history")
            .w_full()
            .grow(1.)
            .min_h(80.)
            .center()
            .child(caption("Avvia la registrazione per vedere chi parla."))
    } else {
        bars(screen)
    };
    panel(
        col()
            .w_full()
            .h_full()
            .gap(10.)
            .child(header)
            .child(chart)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(caption("−30 s"))
                    .child(caption("−20 s"))
                    .child(caption("−10 s"))
                    .child(caption("Adesso")),
            ),
        live,
    )
}

/// Bars of the last 30 seconds: each as tall as the louder channel, split
/// between the system and the microphone by their share, so whoever speaks
/// shows in their colour.
fn bars(screen: &RecordingScreen) -> El {
    let history = screen.live.history.clone();
    canvas_with(move |[width, height], _| {
        const BAR: f32 = 2.;
        const STEP: f32 = 3.;
        let mut shape = Shape::new();
        for row in 1..4 {
            let y = height * row as f32 / 4.;
            shape = shape.stroke([[0., y], [width, y]], 0.5, hairline());
        }
        let columns = ((width / STEP).floor() as usize).max(1);
        let loudest = loudest_by_column(&history, columns);
        for (column, [system, mic]) in loudest.into_iter().enumerate() {
            let total = system.max(mic) * height;
            if total < 1. {
                continue;
            }
            let x = width - (columns - column) as f32 * STEP;
            let mic_height = total * mic / (system + mic);
            shape = shape
                .rect(
                    [x, height - total, BAR, total - mic_height],
                    channel_color(0),
                )
                .rect([x, height - mic_height, BAR, mic_height], channel_color(1));
        }
        shape
    })
    .key("level-history")
    .label("Chi parla negli ultimi 30 secondi")
    .w_full()
    .grow(1.)
    .min_h(80.)
}

/// The last 30 seconds in `columns` equal parts, oldest first: the loudest
/// level of each channel in each, from 0 for silence to 1.
fn loudest_by_column(history: &History, columns: usize) -> Vec<[f32; 2]> {
    let mut loudest = vec![[0f32; 2]; columns];
    let end = history.back().map_or(0, |(at, _)| *at);
    for (at, levels) in history {
        let age = end.saturating_sub(*at) as f32 / HISTORY_MS as f32;
        let Some(column) = columns.checked_sub(1 + (age * columns as f32) as usize) else {
            continue;
        };
        for (held, level) in loudest[column].iter_mut().zip(levels) {
            *held = held.max(level.map_or(0., proportion));
        }
    }
    loudest
}

/// A meter per channel, each with its gain.
pub fn meters<S: RecordingHost>(screen: &RecordingScreen) -> El {
    let live = matches!(screen.state, RecordingState::Recording { .. });
    panel(
        row()
            .w_full()
            .h_full()
            .gap(12.)
            .child(channel::<S>(screen, 0, "Sistema"))
            .child(channel::<S>(screen, 1, "Microfono")),
        live,
    )
}

/// What a meter shows under it.
fn reading(screen: &RecordingScreen, index: usize) -> String {
    let mic_off = index == 1 && !screen.records_mic();
    match (screen.live.levels[index], screen.active()) {
        _ if mic_off => "Spento".into(),
        (_, false) => "—".into(),
        (None, true) => "In ascolto…".into(),
        (Some(sample), true) if sample.rms_dbfs <= -90. => "Silenzio".into(),
        (Some(sample), true) => format!("{:.0} dBFS", sample.peak_dbfs),
    }
}

fn channel<S: RecordingHost>(screen: &RecordingScreen, index: usize, title: &'static str) -> El {
    let gain = screen.gains()[index];
    let enabled = index == 0 || screen.records_mic();
    let hold = screen.live.holds[index];
    let clip = el()
        .key("clip")
        .h(20.)
        .px(8.)
        .radius(10.)
        .center()
        .a11y_hidden();
    let clip = if hold.clipping {
        clip.fill(theme::recording()).child(
            text("CLIP")
                .font(TextStyle::new(11., 700.))
                .color(Color::WHITE),
        )
    } else {
        clip
    };
    col()
        .key(format!("channel-{index}"))
        .grow(1.)
        .w(0.)
        .h_full()
        .gap(8.)
        .items_center()
        .child(clip)
        .child(
            led_meter(screen.live.levels[index], hold, enabled)
                .key(format!("meter-{index}"))
                .label(format!("Livello {title}"))
                .w(30.)
                .grow(1.)
                .min_h(60.),
        )
        .child(label(title))
        .child(caption(reading(screen, index)))
        .child(
            Slider::new(format!("gain-{index}"), gain)
                .range(-60. ..=24.)
                .step(1.)
                .width(100.)
                .label(format!("Guadagno {title}"))
                .hide_label()
                .value_text(format!("{gain:.0} dB"))
                .disabled(screen.preferences.is_none() || !enabled)
                .on_change(move |state: &mut S, value, done| {
                    settings_handlers::change_gain(state, index, value, done)
                })
                .build(kit()),
        )
        .child(caption(format!("guadagno {gain:+.0} dB")))
}

/// A column of lights from the bottom: green, then yellow, then red near
/// full scale, with the held peak lit above the level.
fn led_meter(sample: Option<LevelMeterSample>, hold: PeakHold, enabled: bool) -> El {
    const SEGMENTS: usize = 24;
    const GAP: f32 = 2.;
    canvas_with(move |[width, height], _| {
        let lit = sample.map_or(0, |sample| {
            (proportion(sample.rms_dbfs) * SEGMENTS as f32).round() as usize
        });
        let held = hold.peak_dbfs.map(|peak| {
            ((proportion(peak) * SEGMENTS as f32).round() as usize).clamp(1, SEGMENTS) - 1
        });
        let segment = (height - GAP * (SEGMENTS - 1) as f32) / SEGMENTS as f32;
        let mut shape = Shape::new();
        for index in 0..SEGMENTS {
            let y = height - (index + 1) as f32 * segment - index as f32 * GAP;
            let share = (index + 1) as f32 / SEGMENTS as f32;
            let on = theme::level(share);
            let colour = if !enabled {
                hairline()
            } else if index < lit || Some(index) == held {
                on
            } else {
                kit().c.layer_02
            };
            shape = shape.rounded_rect([0., y, width, segment], 1.5, colour);
        }
        shape
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_column_holds_the_loudest_level_of_its_seconds() {
        let start = 100_000;
        let history = History::from([
            (start - 1_000, [Some(0.), Some(0.)]),
            (start + 1, [Some(-30.), None]),
            (start + 2_000, [Some(-45.), None]),
            (start + 20_001, [None, Some(-30.)]),
            (start + HISTORY_MS, [Some(0.), Some(-60.)]),
        ]);

        assert_eq!(
            loudest_by_column(&history, 3),
            [[0.5, 0.], [0., 0.], [1., 0.5]]
        );
    }

    #[test]
    fn without_history_every_column_is_silent() {
        assert_eq!(loudest_by_column(&History::new(), 2), [[0., 0.], [0., 0.]]);
    }
}
