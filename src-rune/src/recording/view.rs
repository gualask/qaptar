use super::{
    RecordingHost, app_picker_view, capture_target_view, handlers, levels, messages,
    settings_handlers,
};
use crate::ui::{
    select_chip::SelectChip,
    theme::{self, kit},
    widgets::{
        Tone, button, chip, danger_button, field, group, primary_button, quiet_button, status,
    },
};
use qaptar_core::recording::{RecordingState, domain::AudioProfile};
use rune::{El, col, el, row};
use rune_kit::{Menu, MenuItem, Placement};

const PROFILES: [(AudioProfile, &str, &str); 3] = [
    (
        AudioProfile::Speech,
        "Voce",
        "16 kHz · mono · PCM 16 bit, per la trascrizione",
    ),
    (
        AudioProfile::Standard,
        "Standard",
        "48 kHz · stereo · PCM 16 bit",
    ),
    (
        AudioProfile::Studio,
        "Studio",
        "48 kHz · stereo · float 32 bit",
    ),
];

/// The width of the column with the channel meters.
const METERS_WIDTH: f32 = 280.;

/// The recording screen, laid out as a mixer: the settings and the record
/// button on a strip, who is speaking on the left, the meters on the right.
pub fn render<S: RecordingHost>(state: &S, layer: &mut Vec<El>) -> El {
    let screen = state.recording();
    if screen.app_picker_open {
        app_picker_view::render::<S>(screen, layer);
    }
    let mut page = col()
        .w_full()
        .h_full()
        .gap(16.)
        .child(toolbar::<S>(state, layer));
    if let Some(outcome) = outcome::<S>(state) {
        page = page.child(outcome.key("outcome"));
    }
    page.child(
        row()
            .w_full()
            .grow(1.)
            .min_h(0.)
            .gap(16.)
            .child(
                levels::history(screen, status_of(state), elapsed_text(screen.live.elapsed))
                    .grow(1.)
                    .min_w(0.)
                    .h_full(),
            )
            .child(levels::meters::<S>(screen).w(METERS_WIDTH).h_full()),
    )
}

/// `hh:mm:ss` of a capture that has run for `seconds`.
pub fn elapsed_text(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

/// The failure of the last capture, or the WAV it saved.
fn outcome<S: RecordingHost>(state: &S) -> Option<El> {
    let screen = state.recording();
    if let RecordingState::Error { failure } = &screen.state {
        return Some(group([field(
            "Registrazione non riuscita",
            Some(&messages::failure_text(failure)),
            button("Azzera errore", true, handlers::reset::<S>),
        )]));
    }
    let path = screen
        .last_recording
        .as_ref()
        .filter(|_| !screen.active())?;
    let filename = path.file_name().unwrap_or(path.as_os_str());
    Some(group([field(
        "Ultima registrazione",
        Some(&filename.to_string_lossy()),
        row()
            .gap(6.)
            .child(quiet_button("Mostra", true, handlers::reveal_last::<S>))
            .child(button(
                "Trascrivi",
                state.can_transcribe(),
                handlers::transcribe_last::<S>,
            )),
    )]))
}

pub fn status_of<S: RecordingHost>(state: &S) -> El {
    let screen = state.recording();
    match &screen.state {
        RecordingState::Idle => status("Pronto", Tone::Idle),
        RecordingState::Preparing => status("Preparazione cartella…", Tone::Busy),
        RecordingState::Starting => match &screen.recording_app {
            Some(app) => status(format!("In attesa dell'audio di {app}"), Tone::Warning),
            None => status("Avvio…", Tone::Busy),
        },
        RecordingState::Recording { .. } => status("In registrazione", Tone::Live),
        RecordingState::Stopping => status("Salvataggio…", Tone::Busy),
        RecordingState::Error { .. } => status("Errore", Tone::Error),
    }
}

/// The settings, each a menu, and the button that starts or stops.
fn toolbar<S: RecordingHost>(state: &S, layer: &mut Vec<El>) -> El {
    let screen = state.recording();
    let adjustable = !screen.active();
    let mut bar = row()
        .key("recording-toolbar")
        .w_full()
        .gap(14.)
        .px(14.)
        .py(12.)
        .radius(kit().radius.lg)
        .fill(theme::surface())
        .border(1., theme::hairline());
    for chip in capture_target_view::chips::<S>(screen, adjustable, layer) {
        bar = bar.child(chip);
    }
    if let Some(settings) = screen
        .preferences
        .as_ref()
        .map(|preferences| preferences.get())
    {
        let current = PROFILES
            .iter()
            .position(|(profile, ..)| *profile == settings.profile)
            .unwrap_or(0);
        bar = bar
            .child(
                SelectChip {
                    key: "format",
                    title: "Formato",
                    options: PROFILES
                        .iter()
                        .map(|(_, title, _)| title.to_string())
                        .collect(),
                    details: PROFILES
                        .iter()
                        .map(|(.., detail)| Some(detail.to_string()))
                        .collect(),
                    current,
                    width: 120.,
                    enabled: adjustable,
                    open_menu: |state: &mut S| &mut state.recording_mut().open_menu,
                    on_open: None,
                }
                .build(
                    screen.open_menu,
                    |state: &mut S, index, _| {
                        settings_handlers::set_profile(state, PROFILES[index].0)
                    },
                    layer,
                ),
            )
            .child(capture_target_view::microphone::<S>(
                screen, adjustable, layer,
            ));
    }
    bar.child(folder::<S>(state, layer))
        .child(el().grow(1.))
        .child(record_button(state).mt(18.))
}

/// The output folder, with a menu that opens or changes it.
fn folder<S: RecordingHost>(state: &S, layer: &mut Vec<El>) -> El {
    let screen = state.recording();
    let output = screen.recorder.output_dir();
    let changing = screen.folder_request.waiting();
    let name = if changing {
        "Preparazione cartella…".into()
    } else {
        output.file_name().map_or_else(
            || output.display().to_string(),
            |name| name.to_string_lossy().into(),
        )
    };
    let can_configure = screen.preferences.is_some();
    let open = screen.open_menu == Some("folder");
    let menu = Menu::new("folder")
        .label("Cartella")
        .trigger(
            rune_kit::Button::new(name)
                .icon(&rune_kit::glyphs::FOLDER)
                .expanded(open)
                .on_press(|state: &mut S| {
                    let open = &mut state.recording_mut().open_menu;
                    *open = if *open == Some("folder") {
                        None
                    } else {
                        Some("folder")
                    };
                })
                .build(kit())
                .key("folder-button")
                .label(format!("Cartella: {}", output.display())),
        )
        .open(open)
        .placement(Placement::BottomStart)
        .min_width(260.)
        .on_close(|state: &mut S| state.recording_mut().open_menu = None)
        .group_label(output.display().to_string())
        .item(
            MenuItem::new("Apri cartella")
                .key("open-folder")
                .disabled(!can_configure)
                .on_select_tx(|state: &mut S, tx| {
                    state.recording_mut().open_menu = None;
                    settings_handlers::open_output(state, tx);
                }),
        )
        .item(
            MenuItem::new("Cambia cartella…")
                .key("change-folder")
                .disabled(!can_configure || screen.active() || changing)
                .on_select_tx(|state: &mut S, tx| {
                    state.recording_mut().open_menu = None;
                    settings_handlers::choose_output(state, tx);
                }),
        )
        .build(kit(), layer);
    chip("Cartella", menu)
}

/// Starts the capture, or stops it.
fn record_button<S: RecordingHost>(state: &S) -> El {
    let screen = state.recording();
    match &screen.state {
        RecordingState::Idle | RecordingState::Error { .. } => {
            primary_button("Registra", screen.can_record(), handlers::start::<S>)
        }
        RecordingState::Preparing | RecordingState::Starting | RecordingState::Recording { .. } => {
            danger_button("Ferma", true, handlers::stop::<S>)
        }
        RecordingState::Stopping => danger_button("Ferma", false, handlers::stop::<S>),
    }
}
