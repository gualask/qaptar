//! What to record beyond the system mix, where the platform offers it: one
//! app, the output device, the microphone that follows the app.

use qaptar_core::recording::domain::{CaptureMode, MicMode, RenderDeviceInfo};
use rune::{El, ScrollSpec, TextStyle, col, oklch, row, text_input};

use super::{RecordingHost, RecordingScreen, handlers};
use crate::ui::{action, button, card, label, muted};

/// The sidebar's source and output device choices.
pub fn sidebar<S: RecordingHost>(screen: &RecordingScreen, adjustable: bool) -> El {
    let mut section = col().gap(4.).w_full();
    if screen.capabilities.app_capture {
        let app = matches!(screen.capture_mode(), CaptureMode::App { .. });
        section = section.child(muted("Sorgente")).child(
            row()
                .gap(6.)
                .child(action("Sistema", adjustable, !app, |state: &mut S, _| {
                    handlers::set_capture_mode(state, false)
                }))
                .child(action("App", adjustable, app, |state: &mut S, _| {
                    handlers::set_capture_mode(state, true)
                })),
        );
    }
    if screen.capabilities.output_device_choice {
        section = section
            .child(muted("Dispositivo di uscita"))
            .child(output_devices::<S>(screen, adjustable))
            .child(muted("Per l'audio di sistema e per riconoscere quando l'app suona.").wrap());
    }
    section
}

fn output_devices<S: RecordingHost>(screen: &RecordingScreen, adjustable: bool) -> El {
    let current = screen.render_device_id();
    let default_name = |pick: fn(&RenderDeviceInfo) -> bool| {
        screen
            .render_devices
            .iter()
            .find(|device| pick(device))
            .map(|device| format!(" ({})", device.name))
            .unwrap_or_default()
    };
    let mut choices: Vec<(Option<String>, String)> = vec![
        (
            None,
            format!("Predefinito{}", default_name(|device| device.is_default)),
        ),
        (
            Some("communications".into()),
            format!(
                "Comunicazioni{}",
                default_name(|device| device.is_default_communications)
            ),
        ),
    ];
    choices.extend(
        screen
            .render_devices
            .iter()
            .map(|device| (Some(device.id.clone()), device.name.clone())),
    );
    let mut list = col().gap(5.).w_full();
    for (index, (id, title)) in choices.into_iter().enumerate() {
        let selected = id == current;
        list = list.child(
            action(title, adjustable, selected, move |state: &mut S, _| {
                handlers::set_render_device(state, id.clone())
            })
            .key(format!("output-device-{index}"))
            .w_full(),
        );
    }
    list.child(button(
        "Aggiorna dispositivi",
        adjustable,
        |state: &mut S, _| handlers::refresh_render_devices(state),
    ))
}

/// The microphone modes; `Auto` only where an app can be recorded.
pub fn microphone<S: RecordingHost>(screen: &RecordingScreen, adjustable: bool) -> El {
    let saved = screen
        .preferences
        .as_ref()
        .map(|preferences| preferences.get().mic_mode)
        .unwrap_or_default();
    let mode = screen.capture_mode();
    let mut choices = row().gap(6.);
    for (choice, title) in [
        (MicMode::Off, "Spento"),
        (MicMode::On, "Acceso"),
        (MicMode::Auto, "Auto"),
    ] {
        choices = choices.child(action(
            title,
            adjustable,
            choice == saved,
            move |state: &mut S, _| handlers::set_mic(state, choice),
        ));
    }
    let note = match (saved, &mode) {
        (MicMode::Auto, CaptureMode::App { .. }) => {
            Some("Il microfono si registra solo mentre l'app lo usa.")
        }
        (MicMode::Auto, CaptureMode::SystemMix) => {
            Some("Con l'audio di sistema, Auto equivale ad Acceso.")
        }
        _ => None,
    };
    let mut section = col().gap(4.).w_full().child(choices);
    if let Some(note) = note {
        section = section.child(muted(note).wrap());
    }
    section
}

/// The app to record, in the recording panel.
pub fn app_picker<S: RecordingHost>(screen: &RecordingScreen) -> El {
    let query = screen.app_query.text.trim().to_lowercase();
    let mut list = col().gap(4.);
    let mut shown = 0;
    for (index, entry) in screen.apps.iter().enumerate() {
        if !query.is_empty() && !entry.display.to_lowercase().contains(&query) {
            continue;
        }
        shown += 1;
        let selector = entry.selector.clone();
        let selected = screen.selected_app.as_ref() == Some(&entry.selector);
        list = list.child(
            action(
                entry.display.clone(),
                true,
                selected,
                move |state: &mut S, _| handlers::select_app(state, selector.clone()),
            )
            .key(format!("app-{index}"))
            .w_full(),
        );
    }
    if shown == 0 {
        list = list.child(muted(if screen.apps_playing_only {
            "Nessuna app sta riproducendo audio."
        } else {
            "Nessuna app trovata."
        }));
    }
    let selected = screen.selected_app.as_ref().map_or_else(
        || "Nessuna app scelta".to_string(),
        |app| format!("App scelta · {}", app.display()),
    );
    card()
        .child(label(selected))
        .child(
            row()
                .gap(6.)
                .flex_wrap()
                .center_y()
                .child(
                    text_input(&screen.app_query, TextStyle::new(13., 450.))
                        .key("app-query")
                        .label("Cerca app")
                        .placeholder("Cerca app", oklch(0.65, 0.035, 258.))
                        .single_line()
                        .w(180.)
                        .padding(7.)
                        .radius(6.)
                        .fill(oklch(0.33, 0.02, 255.))
                        .color(oklch(0.96, 0.01, 255.))
                        .on_edit(|state: &mut S| &mut state.recording_mut().app_query),
                )
                .child(action(
                    "Solo app con audio",
                    true,
                    screen.apps_playing_only,
                    handlers::toggle_apps_playing_only::<S>,
                ))
                .child(button("Aggiorna elenco", true, |state: &mut S, _| {
                    handlers::refresh_apps(state)
                })),
        )
        .child(
            col()
                .key("apps")
                .h(160.)
                .w_full()
                .scroll(ScrollSpec::default())
                .child(list),
        )
        .child(
            muted("La registrazione parte quando l'app scelta inizia a riprodurre audio.").wrap(),
        )
}
