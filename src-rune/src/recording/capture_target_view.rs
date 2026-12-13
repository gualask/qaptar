//! What to record beyond the system mix, where the platform offers it: one
//! app, the output device, the microphone that follows the app.

use qaptar_core::recording::domain::{AppSelector, COMMUNICATIONS_DEVICE, CaptureMode, MicMode};
use rune::El;

use super::{RecordingHost, RecordingScreen, app_picker_handlers, settings_handlers};
use crate::ui::widgets::{SelectChip, name as name_of};

/// The id of the default output device among the menu's choices.
const DEFAULT_DEVICE: &str = "default";

fn open_menu<S: RecordingHost>(state: &mut S) -> &mut Option<&'static str> {
    &mut state.recording_mut().open_menu
}

/// The source and output device settings, where the platform has them.
pub fn chips<S: RecordingHost>(
    screen: &RecordingScreen,
    adjustable: bool,
    layer: &mut Vec<El>,
) -> Vec<El> {
    let mut chips = Vec::new();
    if screen.capabilities.app_capture {
        let app = matches!(screen.capture_mode(), CaptureMode::App { .. });
        let app_option = match chosen_app(screen).filter(|_| app) {
            Some(name) => format!("App: {name}"),
            None => "Un'app…".to_string(),
        };
        chips.push(
            SelectChip {
                key: "source",
                title: "Sorgente",
                options: vec!["Audio di sistema".into(), app_option],
                details: vec![
                    Some("Tutto quello che il computer riproduce".into()),
                    Some("Solo l'audio dell'app scelta".into()),
                ],
                current: usize::from(app),
                width: 170.,
                enabled: adjustable,
                open_menu: open_menu::<S>,
            }
            .build(
                screen.open_menu,
                move |state: &mut S, index, _| match (index, app) {
                    (0, _) => settings_handlers::set_capture_mode(state, false),
                    (_, true) => app_picker_handlers::open_app_picker(state),
                    (_, false) => settings_handlers::set_capture_mode(state, true),
                },
                layer,
            ),
        );
    }
    if screen.capabilities.output_device_choice {
        chips.push(output_device::<S>(screen, adjustable, layer));
    }
    chips
}

/// The name of the app an app capture records. The list may have been
/// refreshed without the app: fall back to what the selector names.
fn chosen_app(screen: &RecordingScreen) -> Option<String> {
    let selector = screen.selected_app.as_ref()?;
    Some(
        screen
            .apps
            .iter()
            .find(|entry| entry.selector == *selector)
            .map_or_else(
                || match selector {
                    AppSelector::ByName { name } => name.clone(),
                    AppSelector::ByExePath { exe_path } => name_of(exe_path),
                },
                |entry| entry.display.clone(),
            ),
    )
}

fn output_device<S: RecordingHost>(
    screen: &RecordingScreen,
    adjustable: bool,
    layer: &mut Vec<El>,
) -> El {
    let default_name = |pick: fn(&qaptar_core::recording::domain::RenderDeviceInfo) -> bool| {
        screen
            .render_devices
            .iter()
            .find(|device| pick(device))
            .map(|device| device.name.clone())
    };
    let mut ids = vec![
        DEFAULT_DEVICE.to_string(),
        COMMUNICATIONS_DEVICE.to_string(),
    ];
    let defaults = [
        ("Predefinito", default_name(|device| device.is_default)),
        (
            "Comunicazioni",
            default_name(|device| device.is_default_communications),
        ),
    ];
    let mut options: Vec<String> = defaults
        .iter()
        .map(|(title, device)| match device {
            Some(device) => format!("{title}: {device}"),
            None => title.to_string(),
        })
        .collect();
    let mut details: Vec<Option<String>> = defaults.into_iter().map(|(_, device)| device).collect();
    for device in &screen.render_devices {
        ids.push(device.id.clone());
        options.push(device.name.clone());
        details.push(None);
    }
    let current_id = screen
        .render_device_id()
        .unwrap_or_else(|| DEFAULT_DEVICE.into());
    let current = ids.iter().position(|id| *id == current_id).unwrap_or(0);
    SelectChip {
        key: "output-device",
        title: "Uscita",
        options,
        details,
        current,
        width: 220.,
        enabled: adjustable,
        open_menu: open_menu::<S>,
    }
    .build(
        screen.open_menu,
        move |state: &mut S, index, _| {
            let id = ids.get(index).filter(|id| *id != DEFAULT_DEVICE).cloned();
            settings_handlers::set_render_device(state, id);
        },
        layer,
    )
}

/// The microphone modes; `Auto` only where an app can be recorded.
pub fn microphone<S: RecordingHost>(
    screen: &RecordingScreen,
    adjustable: bool,
    layer: &mut Vec<El>,
) -> El {
    let saved = screen
        .preferences
        .as_ref()
        .map(|preferences| preferences.get().mic_mode)
        .unwrap_or_default();
    let (modes, options, details): (Vec<MicMode>, Vec<String>, Vec<Option<String>>) =
        if screen.capabilities.app_capture {
            (
                vec![MicMode::Off, MicMode::On, MicMode::Auto],
                vec!["Spento".into(), "Acceso".into(), "Auto".into()],
                vec![
                    Some("Solo l'audio da registrare".into()),
                    Some("Anche la tua voce, mixata con l'audio".into()),
                    Some("Solo mentre l'app usa il microfono".into()),
                ],
            )
        } else {
            (
                vec![MicMode::Off, MicMode::On],
                vec!["Spento".into(), "Acceso".into()],
                vec![
                    Some("Solo l'audio di sistema".into()),
                    Some("Anche la tua voce, mixata con l'audio".into()),
                ],
            )
        };
    let effective = if screen.capabilities.app_capture {
        saved
    } else {
        saved.effective_for(&CaptureMode::SystemMix)
    };
    let current = modes
        .iter()
        .position(|mode| *mode == effective)
        .unwrap_or(0);
    SelectChip {
        key: "microphone",
        title: "Microfono",
        options,
        details,
        current,
        width: 120.,
        enabled: adjustable,
        open_menu: open_menu::<S>,
    }
    .build(
        screen.open_menu,
        move |state: &mut S, index, _| {
            if let Some(mode) = modes.get(index) {
                settings_handlers::set_mic(state, *mode);
            }
        },
        layer,
    )
}
