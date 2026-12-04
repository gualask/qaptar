use qaptar_core::shared::kernel::diagnostic::debug_log;
use rune::{Color, Cx, El, ScrollSpec, TextStyle, col, oklch, row, text};

use super::{
    maintenance,
    state::{State, Workspace},
};
use crate::{
    recording, transcription,
    ui::{UiHost, action, background, button, card, label, muted, outline, panel, surface},
};

pub fn render(state: &State, _: &mut Cx<State>) -> El {
    let mut body = col().w_full().padding(22.).gap(14.);
    if let Some(message) = &state.message {
        body = body.child(
            label(message)
                .wrap()
                .padding(10.)
                .fill(surface())
                .radius(8.),
        );
    }
    if state.show_settings || state.show_maintenance {
        body = body.child(button("Torna al lavoro", true, |state: &mut State, _| {
            state.show_workspace(state.workspace);
        }));
    }
    if state.show_settings {
        if let Some(draft) = &state.transcription.draft {
            body = body.child(transcription::settings_view::render::<State>(draft));
        }
    } else {
        // A pending confirmation takes the place of the screen that asked it.
        let screen = if let Some(confirmation) = &state.confirmation {
            confirmation.render(!state.busy())
        } else if state.show_maintenance {
            maintenance::render(state)
        } else {
            match state.workspace {
                Workspace::Recording => recording::view::render(state),
                Workspace::Transcription => transcription::view::render(state),
            }
        };
        body = body.child(screen);
        if !state.show_maintenance {
            body = body.child(logs(state));
        }
    }
    row()
        .w_full()
        .h_full()
        .fill(background())
        .child(sidebar(state))
        .child(
            col()
                .key("workspace")
                .h_full()
                .grow(1.)
                .min_w(0.)
                .scroll(ScrollSpec::default())
                .child(body),
        )
}

fn sidebar(state: &State) -> El {
    let mut navigation = col().gap(6.).w_full();
    for (mode, title) in [
        (Workspace::Recording, "Registrazione"),
        (Workspace::Transcription, "Trascrizione"),
    ] {
        let active = mode == state.workspace && !state.show_maintenance && !state.show_settings;
        navigation = navigation.child(
            action(title, true, active, move |state: &mut State, _| {
                state.show_workspace(mode);
            })
            .w_full(),
        );
    }
    let mut section = match state.workspace {
        Workspace::Recording => recording::view::sidebar(state),
        Workspace::Transcription => transcription::view::sidebar(state),
    };
    if state.recording.active() && state.workspace != Workspace::Recording {
        section = section.child(muted("Registrazione in corso").wrap());
    }
    if state.transcription.transcribing() && state.workspace != Workspace::Transcription {
        section = section.child(muted("Trascrizione in corso").wrap());
    }
    col()
        .w(214.)
        .h_full()
        .padding(16.)
        .gap(12.)
        .fill(oklch(0.19, 0.023, 258.))
        .border_sides([0., 1., 0., 0.], outline())
        .child(
            text("Qaptar")
                .font(TextStyle::new(22., 720.))
                .color(Color::WHITE),
        )
        .child(navigation)
        .child(
            col()
                .key("sidebar-options")
                .grow(1.)
                .min_h(0.)
                .w_full()
                .scroll(ScrollSpec::default())
                .child(section),
        )
        .child(
            col()
                .gap(6.)
                .child(button(
                    "Manutenzione",
                    !state.show_maintenance,
                    |state: &mut State, _| {
                        state.show_settings = false;
                        state.show_maintenance = true;
                    },
                ))
                .child(button("Esci", !state.busy(), |_: &mut State, tx| tx.quit())),
        )
}

fn logs(state: &State) -> El {
    if !state.show_logs {
        return card().child(button("Mostra log", true, |state: &mut State, _| {
            state.show_logs = true
        }));
    }
    let entries = match state.workspace {
        Workspace::Recording => state.recording.recorder.logs(),
        Workspace::Transcription => state.transcription.asr.logs(),
    };
    let mut lines = col().gap(4.);
    for entry in entries.iter().rev().take(100) {
        let detail = entry
            .path
            .as_deref()
            .map_or_else(String::new, |path| format!(" · {path}"));
        lines = lines.child(
            label(format!("{:?} · {}{detail}", entry.level, entry.message))
                .wrap()
                .selectable(true),
        );
    }
    panel("Log")
        .child(
            row()
                .gap(8.)
                .flex_wrap()
                .child(button("Nascondi log", true, |state: &mut State, _| {
                    state.show_logs = false
                }))
                .child(button(
                    if debug_log::is_enabled() {
                        "Disattiva file di log"
                    } else {
                        "Attiva file di log"
                    },
                    true,
                    recording::handlers::toggle_debug_log::<State>,
                ))
                .child(button(
                    "Svuota log",
                    !entries.is_empty(),
                    |state: &mut State, _| match state.workspace {
                        Workspace::Recording => state.recording.recorder.clear_logs(),
                        Workspace::Transcription => state.transcription.asr.clear_logs(),
                    },
                )),
        )
        .child(
            col()
                .key("logs")
                .h(180.)
                .w_full()
                .scroll(ScrollSpec::default())
                .child(lines),
        )
}
