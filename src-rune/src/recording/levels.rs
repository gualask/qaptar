use rune::{Color, El, Shape, canvas_with, col, oklch, row};
use rune_kit::{Kit, Slider};

use super::{RecordingHost, RecordingScreen, handlers, live::HISTORY_MS};
use crate::ui::{accent, label, muted, outline};

fn channel_color(channel: usize) -> Color {
    if channel == 0 {
        accent()
    } else {
        oklch(0.73, 0.15, 320.)
    }
}

pub fn chart(screen: &RecordingScreen) -> El {
    let history = screen.live.history.clone();
    let graph = canvas_with(move |[width, height], _| {
        let mut shape = Shape::new();
        for row in 1..4 {
            let y = height * row as f32 / 4.;
            shape = shape.stroke([[0., y], [width, y]], 0.5, outline());
        }
        let Some((end, _)) = history.back() else {
            return shape;
        };
        for channel in 0..2 {
            let mut segment = Vec::new();
            for (at, levels) in &history {
                if let Some(db) = levels[channel] {
                    let x = width * (1. - end.saturating_sub(*at) as f32 / HISTORY_MS as f32);
                    let y = (height - 2.) * (-db / 60.).clamp(0., 1.) + 1.;
                    segment.push([x, y]);
                } else if segment.len() > 1 {
                    shape = shape.stroke(std::mem::take(&mut segment), 1.5, channel_color(channel));
                } else {
                    segment.clear();
                }
            }
            if segment.len() > 1 {
                shape = shape.stroke(segment, 1.5, channel_color(channel));
            }
        }
        shape
    })
    .key("level-history")
    .label("Andamento dei livelli negli ultimi 30 secondi")
    .w_full()
    .h(128.);
    col().gap(5.).w_full().child(graph).child(
        row()
            .justify_between()
            .child(muted("−30 s"))
            .child(muted("Adesso")),
    )
}

pub fn channel<S: RecordingHost>(
    screen: &RecordingScreen,
    index: usize,
    title: &'static str,
) -> El {
    let gain = screen.gains()[index];
    let level = screen.live.levels[index];
    let peak = level.map_or_else(
        || "—".into(),
        |sample| format!("{:.0} dBFS", sample.peak_dbfs),
    );
    let meter = canvas_with(move |[width, height], _| {
        let y = height / 2.;
        let shape = Shape::new().stroke([[2., y], [width - 2., y]], 4., outline());
        let Some(sample) = level else { return shape };
        let proportion = (1. + sample.rms_dbfs / 60.).clamp(0., 1.);
        let ink = if sample.peak_dbfs >= -1. {
            oklch(0.70, 0.18, 30.)
        } else {
            channel_color(index)
        };
        shape.stroke([[2., y], [2. + (width - 4.) * proportion, y]], 4., ink)
    })
    .h(7.)
    .w_full();
    col()
        .gap(5.)
        .w(198.)
        .child(
            row()
                .justify_between()
                .child(label(title))
                .child(muted(peak)),
        )
        .child(meter)
        .child(
            row()
                .center_y()
                .gap(7.)
                .child(
                    Slider::new(format!("gain-{index}"), gain)
                        .range(-60. ..=24.)
                        .step(1.)
                        .width(132.)
                        .label(format!("Guadagno {title}"))
                        .hide_label()
                        .value_text(format!("{gain:.0} dB"))
                        .disabled(screen.preferences.is_none())
                        .on_change(move |state: &mut S, value, done| {
                            handlers::change_gain(state, index, value, done)
                        })
                        .build(&Kit::neutral(true)),
                )
                .child(muted(format!("{gain:+.0} dB"))),
        )
}
