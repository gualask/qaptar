mod maintenance;
mod recording;
mod settings;
mod transcription;

use std::path::Path;

use rune::{Color, Cx, El, ScrollSpec, TextStyle, Tx, col, oklch, row, text};

use crate::state::{State, Workspace};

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
        body = body.child(button("Torna al lavoro", true, |state, _| {
            switch_workspace(state, state.workspace);
        }));
    }
    if state.show_settings {
        if let Some(draft) = &state.settings_draft {
            body = body.child(settings::render(draft));
        }
    } else if state.show_maintenance {
        body = body.child(maintenance::render(state));
    } else {
        body = body
            .child(match state.workspace {
                Workspace::Recording => recording::render(state),
                Workspace::Transcription => transcription::render(state),
            })
            .child(logs(state));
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
            action(title, true, active, move |state, _| {
                switch_workspace(state, mode);
            })
            .w_full(),
        );
    }
    let mut section = match state.workspace {
        Workspace::Recording => recording::sidebar(state),
        Workspace::Transcription => transcription::sidebar(state),
    };
    if state.recording_active() && state.workspace != Workspace::Recording {
        section = section.child(muted("Registrazione in corso").wrap());
    }
    if state.transcribing() && state.workspace != Workspace::Transcription {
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
                    |state, _| {
                        state.show_settings = false;
                        state.show_maintenance = true;
                    },
                ))
                .child(button(
                    "Esci",
                    !state.recording_active() && !state.transcribing(),
                    |_, tx| tx.quit(),
                )),
        )
}

fn switch_workspace(state: &mut State, next: Workspace) {
    state.workspace = next;
    state.show_settings = false;
    state.show_maintenance = false;
    state.confirmation = None;
}

fn logs(state: &State) -> El {
    if !state.show_logs {
        return card().child(button("Mostra log", true, |state, _| {
            state.show_logs = true
        }));
    }
    let entries = match state.workspace {
        Workspace::Recording => state.recorder.logs(),
        Workspace::Transcription => state.asr.logs(),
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
                .child(button("Nascondi log", true, |state, _| {
                    state.show_logs = false
                }))
                .child(button(
                    if qaptar_core::shared::kernel::diagnostic::debug_log::is_enabled() {
                        "Disattiva file di log"
                    } else {
                        "Attiva file di log"
                    },
                    true,
                    crate::recording::toggle_debug_log,
                ))
                .child(button(
                    "Svuota log",
                    !entries.is_empty(),
                    |state, _| match state.workspace {
                        Workspace::Recording => state.recorder.clear_logs(),
                        Workspace::Transcription => state.asr.clear_logs(),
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

fn background() -> Color {
    oklch(0.158, 0.025, 258.)
}
fn surface() -> Color {
    oklch(0.205, 0.028, 258.)
}
fn outline() -> Color {
    oklch(0.31, 0.03, 258.)
}
fn accent() -> Color {
    oklch(0.73, 0.17, 162.)
}

fn card() -> El {
    col()
        .w_full()
        .gap(10.)
        .padding(14.)
        .radius(12.)
        .fill(surface())
        .border(1., outline())
}

fn panel(title: &str) -> El {
    card().child(
        text(title)
            .font(TextStyle::new(17., 640.))
            .color(Color::WHITE),
    )
}

fn heading(title: &str) -> El {
    text(title)
        .font(TextStyle::new(25., 670.))
        .color(Color::WHITE)
}

fn button(
    title: impl Into<String>,
    enabled: bool,
    action_fn: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    action(title, enabled, false, action_fn)
}

fn action(
    title: impl Into<String>,
    enabled: bool,
    primary: bool,
    action_fn: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let title = title.into();
    let fill = match (enabled, primary) {
        (true, true) => accent(),
        (true, false) => oklch(0.29, 0.035, 258.),
        (false, _) => surface(),
    };
    let ink = match (enabled, primary) {
        (true, true) => background(),
        (true, false) => oklch(0.94, 0.014, 255.),
        (false, _) => oklch(0.65, 0.035, 258.),
    };
    let control = row()
        .key(title.clone())
        .role("button")
        .label(title.clone())
        .focusable(enabled)
        .disabled(!enabled)
        .center_y()
        .h(34.)
        .padding(8.)
        .radius(7.)
        .fill(fill)
        .focus_ring(2., 2., accent())
        .child(text(title).font(TextStyle::new(13., 590.)).color(ink));
    if enabled {
        control.on_press_tx(action_fn)
    } else {
        control
    }
}

fn muted(value: impl Into<String>) -> El {
    text(value)
        .font(TextStyle::new(12., 450.))
        .color(oklch(0.73, 0.035, 255.))
}

fn label(value: impl Into<String>) -> El {
    text(value)
        .font(TextStyle::new(13., 450.))
        .color(oklch(0.94, 0.014, 255.))
}

fn name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
        .to_owned()
}
