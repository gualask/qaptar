//! The building blocks of every screen: page header, sections and their
//! rows, buttons, choices and status.

use std::path::Path;

use rune::{Color, El, ScrollSpec, TextStyle, Tx, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, Placement, SegmentedControl, Select, SelectAppearance,
    State, Switch,
};

use super::theme::{accent, hairline, ink, ink_faint, ink_muted, kit, surface};

/// The top of a workspace, whose tab already names it: its status, and its
/// actions on the right.
pub fn status_header(status: El, actions: El) -> El {
    row()
        .w_full()
        .gap(12.)
        .center_y()
        .min_h(40.)
        .child(status)
        .child(el().grow(1.))
        .child(actions)
}

/// A screen's title, its status beside it and its actions on the right; the
/// actions move under the title when the window is too narrow for both.
pub fn page_header(title: &str, status: Option<El>, actions: El) -> El {
    let mut heading = row().gap(12.).center_y().grow(1.).child(
        text(title)
            .font(TextStyle::new(24., 680.))
            .color(Color::WHITE),
    );
    if let Some(status) = status {
        heading = heading.child(status);
    }
    row()
        .w_full()
        .gap(12.)
        .flex_wrap()
        .center_y()
        .min_h(40.)
        .child(heading)
        .child(actions)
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
        .child(side.w(side_width).h_full())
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

/// A setting for a narrow column: what it is, an optional explanation, and its
/// control under them.
pub fn stacked_field(title: &str, description: Option<&str>, control: El) -> El {
    let mut body = col()
        .w_full()
        .px(12.)
        .py(9.)
        .gap(4.)
        .child(label(title).wrap());
    if let Some(description) = description {
        body = body.child(caption(description).wrap());
    }
    body.child(control.mt(4.))
}

/// Content that fills a row of a group, such as a list or a chart.
pub fn block(content: El) -> El {
    col().w_full().px(12.).py(10.).gap(8.).child(content)
}

fn kit_button<S: 'static>(
    variant: ButtonVariant,
    title: impl Into<String>,
    enabled: bool,
    action: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let title = title.into();
    Button::new(title.clone())
        .variant(variant)
        .control_size(ControlSize::Large)
        .disabled(!enabled)
        .on_press_tx(action)
        .build(kit())
        .key(title)
}

/// The one action a screen is for.
pub fn primary_button<S: 'static>(
    title: impl Into<String>,
    enabled: bool,
    action: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    kit_button(ButtonVariant::Submit, title, enabled, action)
}

pub fn button<S: 'static>(
    title: impl Into<String>,
    enabled: bool,
    action: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    kit_button(ButtonVariant::Neutral, title, enabled, action)
}

/// A secondary action that should not draw the eye.
pub fn quiet_button<S: 'static>(
    title: impl Into<String>,
    enabled: bool,
    action: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    kit_button(ButtonVariant::Ghost, title, enabled, action)
}

/// An action that stops or deletes something.
pub fn danger_button<S: 'static>(
    title: impl Into<String>,
    enabled: bool,
    action: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    kit_button(ButtonVariant::Danger, title, enabled, action)
}

/// One choice among a few, each a segment.
pub fn choice<S: 'static>(
    title: &str,
    options: &[&str],
    selected: usize,
    enabled: bool,
    pick: impl Fn(&mut S, usize) + Clone + 'static,
) -> El {
    let mut control = SegmentedControl::new(options, Some(selected))
        .label(title)
        .fit()
        .on_pick(move |state: &mut S, index, _: &mut Tx| pick(state, index));
    if !enabled {
        for index in 0..options.len() {
            control = control.segment_state(index, State::Disabled);
        }
    }
    control.build(kit()).key(format!("choice-{title}"))
}

pub fn switch<S: 'static>(
    title: &str,
    on: bool,
    enabled: bool,
    toggle: impl Fn(&mut S) + 'static,
) -> El {
    Switch::new(on)
        .label(title)
        .hide_label()
        .control_size(ControlSize::Small)
        .disabled(!enabled)
        .on_toggle(toggle)
        .build(kit())
        .key(format!("switch-{title}"))
}

/// A setting of a toolbar: its name over a menu of its choices.
pub struct SelectChip<S> {
    pub key: &'static str,
    pub title: &'static str,
    pub options: Vec<String>,
    /// What each option means, for screen readers.
    pub details: Vec<Option<String>>,
    pub current: usize,
    pub width: f32,
    pub enabled: bool,
    /// Where the state keeps the key of the open menu.
    pub open_menu: fn(&mut S) -> &mut Option<&'static str>,
}

impl<S: 'static> SelectChip<S> {
    pub fn build(
        self,
        open: Option<&'static str>,
        pick: impl Fn(&mut S, usize, &mut Tx) + Clone + 'static,
        layer: &mut Vec<El>,
    ) -> El {
        let title = self.title;
        chip(title, self.menu(open, pick, layer))
    }

    /// The menu alone, for a row that names the setting itself.
    pub fn menu(
        self,
        open: Option<&'static str>,
        pick: impl Fn(&mut S, usize, &mut Tx) + Clone + 'static,
        layer: &mut Vec<El>,
    ) -> El {
        let Self {
            key,
            title,
            options,
            details,
            current,
            width,
            enabled,
            open_menu,
        } = self;
        let chosen = options.clone();
        let mut select = Select::new(key, &options)
            .label(title)
            .current(options.get(current).map(String::as_str))
            .appearance(SelectAppearance::Field)
            .width(width)
            .menu_width(width.max(240.))
            .placement(Placement::BottomStart)
            .open(open == Some(key))
            .disabled(!enabled)
            .on_toggle(move |state: &mut S| {
                let open = open_menu(state);
                *open = if *open == Some(key) { None } else { Some(key) };
            })
            .on_close(move |state: &mut S| *open_menu(state) = None)
            .on_choose(move |state: &mut S, value: &str, tx: &mut Tx| {
                *open_menu(state) = None;
                if let Some(index) = chosen.iter().position(|option| option == value) {
                    pick(state, index, tx);
                }
            });
        if details.iter().any(Option::is_some) {
            select = select.details(&details);
        }
        select.build(kit(), layer)
    }
}

/// A toolbar setting: its name, small, over its control.
pub fn chip(title: &str, control: El) -> El {
    col()
        .gap(5.)
        .child(
            text(title)
                .font(kit().ty.caption())
                .color(ink_faint())
                .ml(2.),
        )
        .child(control)
}

/// A row of a list the user picks from; the chosen one is marked.
pub fn list_item<S: 'static>(
    key: impl Into<String>,
    title: impl Into<String>,
    detail: Option<String>,
    selected: bool,
    enabled: bool,
    pick: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let title = title.into();
    let k = kit();
    let mut item = row()
        .key(key.into())
        .role("radio")
        .label(title.clone())
        .checked(selected)
        .focusable(enabled)
        .disabled(!enabled)
        .w_full()
        .min_h(34.)
        .px(10.)
        .gap(10.)
        .center_y()
        .radius(k.radius.md)
        .focus_ring(2., 1., accent())
        .child(
            el().key("mark")
                .size(3., 16.)
                .radius(1.5)
                .fill(if selected {
                    accent()
                } else {
                    Color::TRANSPARENT
                })
                .a11y_hidden(),
        )
        .child(
            text(title)
                .font(if selected { k.ty.ui_medium } else { k.ty.ui })
                .color(if !enabled {
                    ink_faint()
                } else if selected {
                    ink()
                } else {
                    ink_muted()
                })
                .grow(1.)
                .min_w(0.)
                .a11y_hidden(),
        );
    if let Some(detail) = detail {
        item = item.child(caption(detail).a11y_hidden());
    }
    if selected {
        item = item.fill(k.c.layer_02);
    }
    if enabled {
        item.hover(k.c.hover).press(k.c.pressed).on_press_tx(pick)
    } else {
        item
    }
}

/// How a status reads at a glance.
#[derive(Clone, Copy)]
pub enum Tone {
    Idle,
    Success,
    Busy,
    Live,
    Warning,
    Error,
}

/// A short status beside a title: a dot in its tone and the words.
pub fn status(words: impl Into<String>, tone: Tone) -> El {
    let words = words.into();
    let k = kit();
    let colour = match tone {
        Tone::Idle => ink_faint(),
        Tone::Success => super::theme::success(),
        Tone::Busy => accent(),
        Tone::Live => super::theme::recording(),
        Tone::Warning => super::theme::warning(),
        Tone::Error => k.c.danger.icon,
    };
    row()
        .key("status")
        .role("status")
        .label(words.clone())
        .h(26.)
        .px(10.)
        .gap(7.)
        .center_y()
        .radius(13.)
        .fill(k.c.layer_02)
        .child(el().size(8., 8.).radius(4.).fill(colour).a11y_hidden())
        .child(
            text(words)
                .font(k.ty.small_medium)
                .color(ink())
                .a11y_hidden(),
        )
}

pub fn label(value: impl Into<String>) -> El {
    text(value).font(kit().ty.ui).color(ink())
}

/// Secondary words: explanations, paths, counts.
pub fn caption(value: impl Into<String>) -> El {
    text(value).font(kit().ty.caption()).color(ink_muted())
}

/// The file name of a path, for lists.
pub fn name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
        .to_owned()
}
