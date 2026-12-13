//! How a screen is laid out: its header, its sections on cards and their
//! rows.

use rune::{Color, El, ScrollSpec, TextStyle, col, el, row, text};

use super::{
    theme::{hairline, ink_muted, kit, surface},
    widgets::{caption, label},
};

/// The strip at the top of a workspace: its settings, each a chip, and the
/// action they are for on the right.
pub fn toolbar(key: &str, chips: impl IntoIterator<Item = El>, action: El) -> El {
    row()
        .key(key)
        .w_full()
        .gap(14.)
        .px(14.)
        .py(12.)
        .radius(kit().radius.lg)
        .fill(surface())
        .border(1., hairline())
        .children(chips)
        .child(el().grow(1.))
        // Level with the controls, under the names of the chips.
        .child(action.mt(18.))
}

/// A screen's title.
pub fn page_header(title: &str) -> El {
    row().w_full().min_h(40.).center_y().child(
        text(title)
            .font(TextStyle::new(24., 680.))
            .color(Color::WHITE),
    )
}

/// A titled group of rows on one card, divided by hairlines.
pub fn section(title: &str, rows: impl IntoIterator<Item = El>) -> El {
    col()
        .w_full()
        .gap(8.)
        .child(section_title(title))
        .child(group(rows))
}

/// A section whose card takes the height left to it; the row that should
/// stretch, such as a chart or a list, grows inside it.
pub fn section_fill(title: &str, rows: impl IntoIterator<Item = El>) -> El {
    col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(8.)
        .child(section_title(title))
        .child(group(rows).grow(1.).min_h(0.))
}

/// A section that takes the height left to it; its rows scroll inside the
/// card when they do not fit.
pub fn section_scroll(key: &str, title: &str, rows: impl IntoIterator<Item = El>) -> El {
    col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(8.)
        .child(section_title(title))
        .child(
            card(
                col()
                    .key(key)
                    .w_full()
                    .grow(1.)
                    .min_h(0.)
                    .scroll(ScrollSpec::default())
                    .child(divided(rows)),
            )
            .grow(1.)
            .min_h(0.),
        )
}

fn section_title(title: &str) -> El {
    text(title)
        .font(kit().ty.small_medium)
        .color(ink_muted())
        .ml(4.)
}

/// A screen: its header, then its content in the height left.
pub fn page(header: El, content: El) -> El {
    col()
        .w_full()
        .h_full()
        .gap(16.)
        .child(header)
        .child(content.grow(1.).min_h(0.))
}

/// A wide column that grows and a narrow one of `side` points, side by side
/// and as tall as the screen.
pub fn columns(main: El, side_width: f32, side: El) -> El {
    row()
        .w_full()
        .gap(16.)
        .child(main.grow(1.).min_w(0.).h_full())
        .child(col().w(side_width).h_full().child(side))
}

/// Rows on one card, divided by hairlines.
pub fn group(rows: impl IntoIterator<Item = El>) -> El {
    card(divided(rows))
}

/// The surface of a section.
fn card(content: El) -> El {
    col()
        .w_full()
        .padding(4.)
        .radius(kit().radius.lg)
        .fill(surface())
        .border(1., hairline())
        .child(content.grow(1.).min_h(0.))
}

/// Rows divided by hairlines.
fn divided(rows: impl IntoIterator<Item = El>) -> El {
    let mut card = col().w_full();
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            card = card.child(
                el().key(format!("rule-{index}"))
                    .h(1.)
                    .mx(12.)
                    .fill(hairline())
                    .a11y_hidden(),
            );
        }
        card = card.child(row);
    }
    card
}

/// A setting: what it is on the left, with an optional explanation under it,
/// and its control on the right.
pub fn field(title: &str, description: Option<&str>, control: El) -> El {
    let mut words = col().gap(2.).grow(1.).min_w(0.).child(label(title));
    if let Some(description) = description {
        words = words.child(caption(description).wrap());
    }
    row()
        .w_full()
        .min_h(48.)
        .px(12.)
        .py(8.)
        .gap(16.)
        .center_y()
        .child(words)
        .child(control)
}

/// Content that fills a row of a group, such as a list or a chart.
pub fn block(content: El) -> El {
    col().w_full().px(12.).py(10.).gap(8.).child(content)
}
