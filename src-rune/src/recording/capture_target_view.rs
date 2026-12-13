//! What to record beyond the system mix, where the platform offers it: one
//! app, the output device, the microphone that follows the app.

use qaptar_core::recording::domain::{
    AppSelector, COMMUNICATIONS_DEVICE, CaptureMode, MicMode, RenderDeviceInfo,
};
use rune::El;

use super::{RecordingHost, RecordingScreen, app_picker_handlers, settings_handlers};
use crate::ui::{select_chip::SelectChip, widgets::name as name_of};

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
                on_open: None,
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
    let OutputChoices {
        ids,
        names,
        details,
        current,
    } = output_choices(screen.render_devices.as_deref(), screen.render_device_id());
    SelectChip {
        key: "output-device",
        title: "Uscita",
        options: names,
        details,
        current,
        width: 220.,
        enabled: adjustable,
        open_menu: open_menu::<S>,
        on_open: Some(settings_handlers::refresh_render_devices::<S>),
    }
    .build(
        screen.open_menu,
        move |state: &mut S, index, _| {
            if let Some(id) = ids.get(index) {
                settings_handlers::set_render_device(state, id.clone());
            }
        },
        layer,
    )
}

/// The menu of the output devices, one entry per choice in each list.
struct OutputChoices {
    /// `None` is the default output device.
    ids: Vec<Option<String>>,
    names: Vec<String>,
    details: Vec<Option<String>>,
    current: usize,
}

/// The default outputs, then each of `devices`, the active ones once they
/// are known. A saved device that is not among them stays in the menu, as
/// the current choice: it is still the one a recording would open.
fn output_choices(devices: Option<&[RenderDeviceInfo]>, saved: Option<String>) -> OutputChoices {
    let active = devices.unwrap_or_default();
    let default_name = |pick: fn(&RenderDeviceInfo) -> bool| {
        active
            .iter()
            .find(|device| pick(device))
            .map(|device| device.name.clone())
    };
    let mut ids = vec![None, Some(COMMUNICATIONS_DEVICE.to_string())];
    let mut details = vec![
        default_name(|device| device.is_default),
        default_name(|device| device.is_default_communications),
    ];
    let mut names: Vec<String> = ["Predefinito", "Comunicazioni"]
        .into_iter()
        .zip(&details)
        .map(|(title, device)| match device {
            Some(device) => format!("{title}: {device}"),
            None => title.to_string(),
        })
        .collect();
    for device in active {
        ids.push(Some(device.id.clone()));
        names.push(device.name.clone());
        details.push(None);
    }
    let current = ids.iter().position(|id| *id == saved);
    if current.is_none() {
        ids.push(saved);
        let (name, detail) = match devices {
            Some(_) => (
                "Non disponibile",
                Some("L'uscita scelta è scollegata o disattivata".into()),
            ),
            None => ("Uscita scelta", None),
        };
        names.push(name.into());
        details.push(detail);
    }
    OutputChoices {
        current: current.unwrap_or(ids.len() - 1),
        ids,
        names,
        details,
    }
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
        on_open: None,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str, name: &str) -> RenderDeviceInfo {
        RenderDeviceInfo {
            id: id.into(),
            name: name.into(),
            is_default: id == "speakers",
            is_default_communications: id == "headset",
        }
    }

    fn current(choices: &OutputChoices) -> (Option<&str>, &str) {
        (
            choices.ids[choices.current].as_deref(),
            &choices.names[choices.current],
        )
    }

    #[test]
    fn the_outputs_follow_the_two_defaults_which_name_their_device() {
        let devices = [
            device("speakers", "Altoparlanti"),
            device("headset", "Cuffie"),
        ];
        let choices = output_choices(Some(&devices), Some("headset".into()));

        assert_eq!(
            choices.names,
            [
                "Predefinito: Altoparlanti",
                "Comunicazioni: Cuffie",
                "Altoparlanti",
                "Cuffie"
            ]
        );
        assert_eq!(choices.ids.len(), choices.names.len());
        assert_eq!(choices.details.len(), choices.names.len());
        assert_eq!(current(&choices), (Some("headset"), "Cuffie"));
        assert_eq!(output_choices(Some(&devices), None).current, 0);
        let communications = Some(COMMUNICATIONS_DEVICE.into());
        assert_eq!(output_choices(Some(&devices), communications).current, 1);
    }

    #[test]
    fn a_saved_output_that_is_gone_is_not_shown_as_the_default() {
        let devices = [device("speakers", "Altoparlanti")];
        let choices = output_choices(Some(&devices), Some("headset".into()));

        assert_eq!(current(&choices), (Some("headset"), "Non disponibile"));
        assert_eq!(choices.details.len(), choices.names.len());
    }

    #[test]
    fn until_the_outputs_are_known_the_saved_one_is_not_called_missing() {
        let choices = output_choices(None, Some("headset".into()));

        assert_eq!(current(&choices), (Some("headset"), "Uscita scelta"));
        assert_eq!(choices.names[0], "Predefinito");
    }
}
