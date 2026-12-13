//! The window's titlebar and what it holds.

use qaptar_core::recording::RecordingState;
use rune::{ChromeInsets, El, TextStyle, el, row, text};

use super::{
    state::{State, Workspace},
    view::has_logs,
};
use crate::{
    recording,
    ui::{
        UiHost,
        theme::{self, accent, ink, ink_muted, kit},
        widgets::Tone,
    },
};

/// The top bar's height, which is also the window's titlebar.
pub const TOP_BAR_HEIGHT: f32 = 48.;
/// The window's titlebar: the app's name after the system's window buttons,
/// the two workspaces in the middle, then the capture's badge, the log and
/// the menu with the rest, clear of the buttons on the other side.
pub fn render(state: &State, insets: ChromeInsets, layer: &mut Vec<El>) -> El {
    let recording = state.recording.active().then_some(Tone::Live);
    let transcribing = state.transcription.busy().then_some(Tone::Busy);
    let k = kit();
    let tabs = row()
        .key("workspaces")
        .role("tablist")
        .gap(2.)
        .padding(2.)
        .radius(k.radius.md + 2.)
        .fill(k.c.layer_01)
        .border(1., theme::hairline())
        .child(tab(state, Workspace::Recording, "Registrazione", recording))
        .child(tab(
            state,
            Workspace::Transcription,
            "Trascrizione",
            transcribing,
        ));
    let menu = rune_kit::Menu::new("app-menu")
        .label("Altro")
        .trigger(
            rune_kit::Button::new("⋯")
                .variant(rune_kit::ButtonVariant::Ghost)
                .expanded(state.menu_open)
                .on_press(|state: &mut State| state.menu_open = !state.menu_open)
                .build(k)
                .key("menu")
                .label("Altro"),
        )
        .open(state.menu_open)
        .placement(rune_kit::Placement::BottomEnd)
        .min_width(200.)
        .on_close(|state: &mut State| state.menu_open = false)
        .item(
            rune_kit::MenuItem::new("Manutenzione")
                .key("Manutenzione")
                .checked(state.workspace == Workspace::Maintenance)
                .on_select(|state: &mut State| {
                    state.menu_open = false;
                    state.show_workspace(Workspace::Maintenance);
                }),
        )
        .separator()
        .item(
            rune_kit::MenuItem::new("Esci da Qaptar")
                .key("Esci")
                .disabled(state.busy())
                .on_select_tx(|state: &mut State, tx| {
                    state.menu_open = false;
                    if !state.busy() {
                        tx.quit()
                    }
                }),
        )
        .build(k, layer);
    rune_kit::WindowTitlebar::from_insets(insets)
        .key("top-bar")
        .height(TOP_BAR_HEIGHT)
        .leading_padding(16.)
        .trailing_padding(16.)
        .gap(8.)
        .fill(theme::bar())
        .leading(
            text("Qaptar")
                .font(TextStyle::new(14., 650.))
                .color(ink_muted()),
        )
        .center(tabs)
        .trailing(
            row()
                .gap(8.)
                .center_y()
                .child(recording_badge(state))
                .child(
                    toggle("Log", state.show_logs && has_logs(state), has_logs(state))
                        .on_press(|state: &mut State| state.show_logs = !state.show_logs),
                )
                .child(menu),
        )
        .build(k)
        .border_sides([0., 0., 1., 0.], theme::hairline())
}

/// While a capture runs, a red badge with its time, on every screen; the dot
/// blinks once a second. It leads back to the recording.
fn recording_badge(state: &State) -> El {
    let screen = &state.recording;
    let (words, colour, blink) = match &screen.state {
        RecordingState::Recording { .. } => (
            format!(
                "REC  {}",
                recording::view::elapsed_text(screen.live.elapsed)
            ),
            theme::recording(),
            screen.live.elapsed % 2 == 1,
        ),
        RecordingState::Preparing | RecordingState::Starting => {
            ("In attesa".into(), theme::warning(), false)
        }
        RecordingState::Stopping => ("Salvataggio…".into(), theme::warning(), false),
        _ => return el(),
    };
    let k = kit();
    row()
        .key("recording-badge")
        .role("button")
        .label(format!("Registrazione in corso: {words}"))
        .focusable(true)
        .h(28.)
        .px(12.)
        .gap(8.)
        .center_y()
        .radius(14.)
        .fill(colour.alpha(0.16))
        .border(1., colour.alpha(0.5))
        .hover(colour.alpha(0.24))
        .on_press(|state: &mut State| state.show_workspace(Workspace::Recording))
        .child(
            el().size(9., 9.)
                .radius(4.5)
                .fill(if blink { colour.alpha(0.25) } else { colour })
                .a11y_hidden(),
        )
        .child(
            text(words)
                .font(TextStyle::new(13., 650.).features("'tnum' 1"))
                .color(ink())
                .a11y_hidden(),
        )
        .focus_ring(2., 1., accent())
        .press(k.c.pressed)
}

/// A workspace among the tabs; a dot tells that its work is running.
fn tab(state: &State, workspace: Workspace, title: &'static str, running: Option<Tone>) -> El {
    let selected = state.workspace == workspace;
    let k = kit();
    let mut item = toggle(title, selected, true)
        .role("tab")
        .on_press(move |state: &mut State| state.show_workspace(workspace));
    if selected {
        item = item.fill(k.c.layer_03);
    }
    if let Some(tone) = running {
        let colour = match tone {
            Tone::Live => theme::recording(),
            _ => accent(),
        };
        item = item.child(
            el().key("running")
                .size(7., 7.)
                .radius(3.5)
                .fill(colour)
                .a11y_hidden(),
        );
    }
    item
}

/// A pill of the top bar that is on or off, without its action.
fn toggle(title: &'static str, on: bool, enabled: bool) -> El {
    let k = kit();
    let mut item = row()
        .key(title)
        .role("button")
        .label(title)
        .checked(on)
        .focusable(enabled)
        .disabled(!enabled)
        .h(28.)
        .px(14.)
        .gap(8.)
        .center_y()
        .radius(k.radius.md)
        .focus_ring(2., 1., accent())
        .child(
            text(title)
                .font(k.ty.ui_medium)
                .color(if !enabled {
                    theme::ink_faint()
                } else if on {
                    ink()
                } else {
                    ink_muted()
                })
                .a11y_hidden(),
        );
    if enabled {
        item = item.hover(k.c.hover).press(k.c.pressed);
    }
    if on {
        item = item.fill(k.c.layer_02);
    }
    item
}
