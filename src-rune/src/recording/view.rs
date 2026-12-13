use super::{
    RecordingHost, RecordingScreen, app_picker_view, capture_target_view, handlers, levels,
    messages, open_menu, settings_handlers,
};
use crate::ui::{
    buttons::{button, danger_button, primary_button, quiet_button},
    layout::{field, group, toolbar},
    menu_chip::{MenuChip, MenuRow},
    select_chip::SelectChip,
    widgets::{Tone, name, status},
};
use qaptar_core::recording::{RecordingState, domain::AudioProfile};
use rune::{El, col, row};
use rune_kit::MenuItem;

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
        .child(settings::<S>(state, layer));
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
    Some(group([field(
        "Ultima registrazione",
        Some(&name(path)),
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
fn settings<S: RecordingHost>(state: &S, layer: &mut Vec<El>) -> El {
    let screen = state.recording();
    let adjustable = !screen.active();
    let mut chips = capture_target_view::chips::<S>(screen, adjustable, layer);
    if let Some(preferences) = &screen.preferences {
        let profile = preferences.get().profile;
        chips.push(format::<S>(screen, profile, adjustable, layer));
        chips.push(capture_target_view::microphone::<S>(
            screen, adjustable, layer,
        ));
    }
    chips.push(folder::<S>(state, layer));
    toolbar("recording-toolbar", chips, record_button(state))
}

/// The format of the WAV.
fn format<S: RecordingHost>(
    screen: &RecordingScreen,
    current: AudioProfile,
    adjustable: bool,
    layer: &mut Vec<El>,
) -> El {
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
        current: PROFILES
            .iter()
            .position(|(profile, ..)| *profile == current)
            .unwrap_or(0),
        width: 120.,
        enabled: adjustable,
        open_menu: open_menu::<S>,
        on_open: None,
    }
    .build(
        screen.open_menu,
        |state: &mut S, index, _| settings_handlers::set_profile(state, PROFILES[index].0),
        layer,
    )
}

/// The output folder, with a menu that opens or changes it.
fn folder<S: RecordingHost>(state: &S, layer: &mut Vec<El>) -> El {
    let screen = state.recording();
    let output = screen.recorder.output_dir();
    let changing = screen.folder_request.waiting();
    let can_configure = screen.preferences.is_some();
    MenuChip {
        key: "folder",
        title: "Cartella",
        value: (!changing).then(|| name(&output)),
        placeholder: "Preparazione…",
        heading: Some(output.display().to_string()),
        width: 170.,
        enabled: true,
        open_menu: open_menu::<S>,
        on_open: None,
    }
    .build(
        screen.open_menu,
        vec![
            MenuRow::new(
                MenuItem::new("Apri cartella")
                    .key("open-folder")
                    .disabled(!can_configure),
                settings_handlers::open_output::<S>,
            ),
            MenuRow::new(
                MenuItem::new("Cambia cartella…")
                    .key("change-folder")
                    .disabled(!can_configure || screen.active() || changing),
                settings_handlers::choose_output::<S>,
            ),
        ],
        layer,
    )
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
