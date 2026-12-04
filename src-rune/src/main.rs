mod maintenance;
mod recording;
mod settings;
mod state;
mod transcription;
mod tray;
mod ui;
mod view;

use rune::{App, AppSpec, Tray, TrayEvent, TrayItem, TraySpec};
use tray::RecordingIcon;

fn main() {
    let mut spec = AppSpec::new("Qaptar", (1000., 690.), state::State::load, view::render);
    spec.min_size = Some((720., 480.));
    spec.poll = Some(recording::live::poll);
    let app = App::new(spec).on_quit_request(|state, _| {
        if state.recording_active() || state.transcribing() {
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
            let mut state = state::State::load();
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
                    if state.recording_active() || state.transcribing() {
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
                if state.recording_active() || state.transcribing() {
                    state.message = Some("Ferma le operazioni prima di chiudere Qaptar.".into());
                    rune::CloseResponse::Defer
                } else {
                    rune::CloseResponse::Close
                }
            })
        }
    };
    app.init(move || {
        let mut state = state::State::load();
        state.window = Some(handle);
        state.tray = tray.ok();
        state
    })
    .run();
}
