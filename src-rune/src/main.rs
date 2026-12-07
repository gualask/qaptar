// A release build opens no console window behind Qaptar on Windows; a
// debug build keeps it for Rune's warnings. The attribute does nothing on
// other platforms.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod recording;
mod transcription;
mod ui;

use app::state::State;
use recording::tray_icon::RecordingIcon;
use rune::{App, AppSpec, Titlebar, Tray, TrayEvent, TrayItem, TraySpec};
use ui::UiHost;

fn main() {
    // Every screen is laid out to fit this size without scrolling, as the
    // Tauri window was.
    let mut spec = AppSpec::new("Qaptar", (1100., 720.), State::load, app::view::render);
    spec.min_size = Some((1100., 720.));
    spec.poll = Some(recording::live::poll::<State>);
    // The top bar is the window's titlebar: the system's window buttons sit
    // over it, on the left on macOS and on the right on Windows.
    let app = App::new(spec)
        .titlebar(Titlebar::new(app::top_bar::TOP_BAR_HEIGHT))
        .on_quit_request(|state, _| {
            if state.busy() {
                state.message = Some("Ferma le operazioni prima di uscire da Qaptar.".into());
                rune::QuitResponse::Defer
            } else {
                rune::QuitResponse::Quit
            }
        });
    let handle = app.handle();

    #[cfg(any(debug_assertions, feature = "tooling"))]
    if rune::tooling::Args::parse().headless() {
        app.init(move || {
            let mut state = State::load();
            state.window = Some(handle);
            state
        })
        .run();
        return;
    }

    let tray_handle = handle.clone();
    let tray = Tray::new(
        TraySpec::new("com.andrea.qaptar", "Qaptar", RecordingIcon::Idle.image())
            .tooltip("Qaptar · Pronto")
            .menu(vec![TrayItem::action("quit", "Esci da Qaptar")]),
        move |event| match event {
            TrayEvent::Activate { .. } => tray_handle.open(),
            TrayEvent::Menu(id) if id == "quit" => {
                let window = tray_handle.clone();
                tray_handle.update(move |state, tx| {
                    if state.busy() {
                        state.message =
                            Some("Ferma le operazioni prima di uscire da Qaptar.".into());
                        window.open();
                    } else {
                        tx.quit();
                    }
                });
            }
            _ => {}
        },
    );
    let app = match &tray {
        Ok(_) => app.keep_running(),
        Err(error) => {
            eprintln!("Qaptar tray: {error}");
            app.on_close_request(|state, _| {
                if state.busy() {
                    state.message = Some("Ferma le operazioni prima di chiudere Qaptar.".into());
                    rune::CloseResponse::Defer
                } else {
                    rune::CloseResponse::Close
                }
            })
        }
    };
    app.init(move || {
        let mut state = State::load();
        state.window = Some(handle);
        state.tray = tray.ok();
        state
    })
    .run();
}
