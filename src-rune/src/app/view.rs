use qaptar_core::{recording::LogLevel, shared::kernel::diagnostic::debug_log};
use rune::{Cx, El, ScrollSpec, col, el, row};

use super::{
    maintenance,
    state::{State, Workspace},
    top_bar,
};
use crate::{
    recording, transcription,
    ui::{
        UiHost,
        theme::{self, kit},
        widgets::{block, caption, group, label, quiet_button},
    },
};

pub fn render(state: &State, cx: &mut Cx<State>) -> El {
    let mut body = col()
        .key("workspace")
        .w_full()
        .grow(1.)
        .min_h(0.)
        .px(28.)
        .pt(20.)
        .pb(20.)
        .gap(16.);
    if let Some(message) = &state.message {
        body = body.child(notice(message));
    }
    let mut overlays = Vec::new();
    // Each screen has its own key, so Rune never hands one screen's elements
    // to the next.
    let screen = match state.workspace {
        Workspace::Recording => recording::view::render(state, &mut overlays).key("recording"),
        Workspace::Transcription => match &state.transcription.draft {
            Some(draft) => transcription::settings_view::render::<State>(
                &state.transcription,
                draft,
                &mut overlays,
            )
            .key("transcription-settings"),
            None => transcription::view::render(state).key("transcription"),
        },
        Workspace::Maintenance => maintenance::render(state).key("maintenance"),
    };
    body = body.child(screen.grow(1.).min_h(0.));
    if state.show_logs && has_logs(state) {
        body = body.child(logs(state));
    }
    if let Some(confirmation) = &state.confirmation {
        confirmation.render(!state.busy(), &mut overlays);
    }
    let bar = top_bar::render(state, cx.chrome_insets(), &mut overlays);
    rune_kit::root(
        col()
            .w_full()
            .h_full()
            .fill(theme::background())
            .child(bar)
            .child(body),
        overlays,
    )
}

/// A message about the last operation, until the user closes it.
fn notice(message: &str) -> El {
    row()
        .key("notice")
        .role("status")
        .label(message)
        .w_full()
        .gap(12.)
        .center_y()
        .pl(14.)
        .pr(6.)
        .py(6.)
        .radius(kit().radius.lg)
        .fill(kit().c.layer_02)
        .border(1., kit().c.border_strong)
        .child(label(message).wrap().grow(1.).min_w(0.).selectable(true))
        .child(quiet_button("Chiudi", true, |state: &mut State, _| {
            state.message = None
        }))
}

/// The screens with an event log: recording and the transcription page.
pub(super) fn has_logs(state: &State) -> bool {
    match state.workspace {
        Workspace::Recording => true,
        Workspace::Transcription => state.transcription.draft.is_none(),
        Workspace::Maintenance => false,
    }
}

/// The log of the current screen, under it, at a fixed height.
fn logs(state: &State) -> El {
    let entries = match state.workspace {
        Workspace::Transcription => state.transcription.asr.logs(),
        _ => state.recording.recorder.logs(),
    };
    let mut lines = col().gap(6.).w_full();
    if entries.is_empty() {
        lines = lines.child(caption("Nessun evento."));
    }
    for entry in entries.iter().rev().take(100) {
        let colour = match entry.level {
            LogLevel::Info => theme::ink_faint(),
            LogLevel::Warn => theme::warning(),
            LogLevel::Error => kit().c.danger.icon,
        };
        let mut words = col()
            .gap(1.)
            .grow(1.)
            .min_w(0.)
            .child(label(&entry.message).wrap().selectable(true));
        if let Some(path) = &entry.path {
            words = words.child(caption(path).wrap().selectable(true));
        }
        lines = lines.child(
            row()
                .gap(8.)
                .w_full()
                .child(
                    el().size(6., 6.)
                        .mt(7.)
                        .radius(3.)
                        .fill(colour)
                        .a11y_hidden(),
                )
                .child(words),
        );
    }
    group([block(
        col()
            .gap(8.)
            .w_full()
            .h_full()
            .child(
                row()
                    .gap(4.)
                    .center_y()
                    .child(label("Log").grow(1.))
                    .child(quiet_button(
                        if debug_log::is_enabled() {
                            "Disattiva file di log"
                        } else {
                            "Attiva file di log"
                        },
                        true,
                        recording::settings_handlers::toggle_debug_log::<State>,
                    ))
                    .child(quiet_button(
                        "Svuota log",
                        !entries.is_empty(),
                        |state: &mut State, _| match state.workspace {
                            Workspace::Transcription => state.transcription.asr.clear_logs(),
                            _ => state.recording.recorder.clear_logs(),
                        },
                    )),
            )
            .child(
                col()
                    .key("logs")
                    .grow(1.)
                    .min_h(0.)
                    .w_full()
                    .scroll(ScrollSpec::default())
                    .child(lines),
            ),
    )
    .grow(1.)
    .min_h(0.)])
    .h(190.)
}
