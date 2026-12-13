use rune::{El, ScrollSpec, TextStyle, col, row, text_input};
use rune_kit::Dialog;

use super::{RecordingHost, RecordingScreen, app_picker_handlers};
use crate::ui::{
    buttons::{button, quiet_button},
    theme::{ink, ink_faint, kit},
    widgets::{caption, list_item, switch},
};

/// The dialog that picks the app to record, with a search and the apps that
/// play audio first.
pub fn render<S: RecordingHost>(screen: &RecordingScreen, layer: &mut Vec<El>) {
    let query = screen.app_query.text.trim().to_lowercase();
    let mut list = col().gap(2.).w_full();
    let mut shown = 0;
    for (index, entry) in screen.apps.iter().enumerate() {
        if !query.is_empty() && !entry.display.to_lowercase().contains(&query) {
            continue;
        }
        shown += 1;
        let selector = entry.selector.clone();
        let selected = screen.selected_app.as_ref() == Some(&entry.selector);
        list = list.child(list_item(
            format!("app-{index}"),
            entry.display.clone(),
            None,
            selected,
            true,
            move |state: &mut S, _| app_picker_handlers::select_app(state, selector.clone()),
        ));
    }
    if shown == 0 {
        list = list.child(
            caption(if screen.apps_request.waiting() {
                "Ricerca delle app…"
            } else if screen.apps_playing_only {
                "Nessuna app sta riproducendo audio."
            } else {
                "Nessuna app trovata."
            })
            .px(10.)
            .py(8.),
        );
    }
    let k = kit();
    Dialog::new("app-picker", "Scegli l'app da registrare")
        .description("La registrazione parte quando l'app scelta inizia a riprodurre audio.")
        .fit()
        .width(480.)
        .open(true)
        .close_label("Chiudi")
        .on_close(|state: &mut S| app_picker_handlers::close_app_picker(state))
        .child(
            col()
                .key("app-picker-body")
                .w_full()
                .gap(10.)
                .px(16.)
                .pb(16.)
                .child(
                    row()
                        .gap(10.)
                        .center_y()
                        .w_full()
                        .child(
                            text_input(&screen.app_query, TextStyle::new(13., 450.))
                                .key("app-query")
                                .label("Cerca app")
                                .placeholder("Cerca app", ink_faint())
                                .single_line()
                                .grow(1.)
                                .min_w(0.)
                                .px(10.)
                                .py(7.)
                                .radius(k.radius.md)
                                .fill(k.c.layer_02)
                                .border(1., k.c.border_base)
                                .color(ink())
                                .on_edit(|state: &mut S| &mut state.recording_mut().app_query),
                        )
                        .child(switch(
                            "Solo app con audio",
                            screen.apps_playing_only,
                            true,
                            |state: &mut S| app_picker_handlers::toggle_apps_playing_only(state),
                        ))
                        .child(caption("Solo con audio")),
                )
                .child(
                    col()
                        .key("apps")
                        .h(260.)
                        .w_full()
                        .scroll(ScrollSpec::default())
                        .child(list),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.)
                        .child(quiet_button("Aggiorna elenco", true, |state: &mut S, _| {
                            app_picker_handlers::refresh_apps(state)
                        }))
                        .child(rune::el().grow(1.))
                        .child(button("Chiudi", true, |state: &mut S, _| {
                            app_picker_handlers::close_app_picker(state)
                        })),
                ),
        )
        .build(kit(), layer);
}
