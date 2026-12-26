//! The controls and the words of every screen: choices, switches, lists,
//! status and texts.

use std::path::Path;

use rune::{Color, El, IntoTextStr, Tx, col, el, row, text};
use rune_kit::{ControlSize, SegmentedControl, State, Switch};

use super::theme::{accent, ink, ink_faint, ink_muted, kit};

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

/// A row of a list the user picks from, with an optional detail under its
/// title; the chosen one is marked.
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
        .child(chosen_mark(selected));
    let mut words = col()
        .gap(2.)
        .grow(1.)
        .min_w(0.)
        .a11y_hidden()
        .child(list_title(title, selected, enabled));
    if let Some(detail) = detail {
        words = words.child(caption(detail.clone()).truncate());
        item = item.description(detail).py(6.);
    }
    item = item.child(words);
    if selected {
        item = item.fill(k.c.layer_02);
    }
    if enabled {
        item.hover(k.c.hover).press(k.c.pressed).on_press(pick)
    } else {
        item
    }
}

/// The bar beside the chosen row of a list; the others keep its place empty.
fn chosen_mark(selected: bool) -> El {
    let colour = if selected {
        accent()
    } else {
        Color::TRANSPARENT
    };
    el().key("mark")
        .size(3., 16.)
        .radius(1.5)
        .fill(colour)
        .a11y_hidden()
}

fn list_title(title: String, selected: bool, enabled: bool) -> El {
    let ty = &kit().ty;
    let (font, colour) = match (enabled, selected) {
        (false, true) => (ty.ui_medium, ink_faint()),
        (false, false) => (ty.ui, ink_faint()),
        (true, true) => (ty.ui_medium, ink()),
        (true, false) => (ty.ui, ink_muted()),
    };
    text(title).font(font).color(colour)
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

pub fn label(value: impl IntoTextStr) -> El {
    text(value).font(kit().ty.ui).color(ink())
}

/// Secondary words: explanations, paths, counts.
pub fn caption(value: impl IntoTextStr) -> El {
    text(value).font(kit().ty.caption()).color(ink_muted())
}

/// The last name of a path, which is how the user sees a file or a folder.
pub fn name(path: impl AsRef<Path>) -> String {
    let path = path.as_ref();
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_without_a_last_name_is_shown_whole() {
        assert_eq!(name("recordings/meeting.wav"), "meeting.wav");
        assert_eq!(name("/"), "/");
    }
}
