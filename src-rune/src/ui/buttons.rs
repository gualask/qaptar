//! The buttons, by what their action means to the user.

use rune::{El, Icon, Tx};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant};

use super::theme::kit;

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

/// Deletes one thing of a list, named by `title` for whoever cannot see the
/// icon.
pub fn delete_button<S: 'static>(
    title: &str,
    enabled: bool,
    action: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    static TRASH: Icon = Icon {
        name: "trash",
        view: 16.,
        body: r#"<path d="M2.5 4.5H13.5M6 4.5V2.5H10V4.5M4 4.5L4.5 13.5H11.5L12 4.5M6.75 7V11M9.25 7V11" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };
    IconButton::new(&TRASH)
        .variant(IconButtonVariant::GhostDanger)
        .label(title)
        .help(title)
        .disabled(!enabled)
        .on_press_tx(action)
        .build(kit())
        .key(title)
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
