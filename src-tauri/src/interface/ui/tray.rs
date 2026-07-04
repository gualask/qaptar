use tauri::menu::MenuBuilder;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};

use crate::features::recording::{RecordingService, RecordingState};
use crate::features::transcription::{TranscriptionService, TranscriptionState};

const MAIN_WINDOW_LABEL: &str = "main";
const TRAY_ID: &str = "tray";

const MENU_QUIT_ID: &str = "quit";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrayState {
    Idle,
    Recording,
    Error,
}

fn tray_state(state: &RecordingState) -> TrayState {
    match state {
        RecordingState::Idle => TrayState::Idle,
        RecordingState::Starting { .. } => TrayState::Recording,
        RecordingState::Recording { .. } => TrayState::Recording,
        RecordingState::Stopping { .. } => TrayState::Recording,
        RecordingState::Error { .. } => TrayState::Error,
    }
}

#[cfg(windows)]
fn windows_tray_icon_for_state(state: TrayState) -> Option<tauri::image::Image<'static>> {
    use std::sync::OnceLock;

    static IDLE: OnceLock<Option<tauri::image::Image<'static>>> = OnceLock::new();
    static RECORDING: OnceLock<Option<tauri::image::Image<'static>>> = OnceLock::new();
    static ERROR: OnceLock<Option<tauri::image::Image<'static>>> = OnceLock::new();

    fn load(bytes: &'static [u8]) -> Option<tauri::image::Image<'static>> {
        tauri::image::Image::from_bytes(bytes)
            .ok()
            .map(|i| i.to_owned())
    }

    let cached = match state {
        TrayState::Idle => {
            IDLE.get_or_init(|| load(include_bytes!("../../../icons/tray/qaptar_idle.ico")))
        }
        TrayState::Recording => RECORDING
            .get_or_init(|| load(include_bytes!("../../../icons/tray/qaptar_recording.ico"))),
        TrayState::Error => {
            ERROR.get_or_init(|| load(include_bytes!("../../../icons/tray/qaptar_error.ico")))
        }
    };

    // Avoid cloning the cached RGBA buffer; borrow it for the duration of `set_icon()`.
    cached
        .as_ref()
        .map(|img| tauri::image::Image::new(img.rgba(), img.width(), img.height()))
}

pub fn update_tray_for_state<R: Runtime>(app: &AppHandle<R>, state: &RecordingState) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };

    let tooltip = match tray_state(state) {
        TrayState::Idle => "qaptar — idle",
        TrayState::Recording => "qaptar — recording",
        TrayState::Error => "qaptar — error",
    };

    #[cfg(windows)]
    {
        let _ = tray.set_icon(windows_tray_icon_for_state(tray_state(state)));
        let _ = tray.set_tooltip(Some(tooltip));
    }

    #[cfg(not(windows))]
    {
        let _ = tray.set_tooltip(Some(tooltip));
    }
}

fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };

    let _ = window.show();
    let _ = window.set_focus();
}

fn app_is_busy<R: Runtime>(app: &AppHandle<R>) -> bool {
    let recording_state = app.state::<RecordingService>().state();
    let recording_busy = matches!(
        recording_state,
        RecordingState::Starting { .. }
            | RecordingState::Recording { .. }
            | RecordingState::Stopping { .. }
    );

    let transcription_state = app.state::<TranscriptionService>().state();
    let transcription_busy = matches!(transcription_state, TranscriptionState::Running { .. });

    recording_busy || transcription_busy
}

pub fn build_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app).text(MENU_QUIT_ID, "Quit").build()?;

    let mut tray = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("qaptar — idle")
        .on_menu_event(|app, event| {
            if event.id().as_ref() == MENU_QUIT_ID {
                if app_is_busy(app) {
                    show_main_window(app);
                    crate::interface::ui::events::emit_app_quit_requested(app);
                    return;
                }
                app.exit(0);
            }
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            ) {
                show_main_window(tray.app_handle());
            }
        })
        .show_menu_on_left_click(false);

    #[cfg(windows)]
    {
        if let Some(icon) = windows_tray_icon_for_state(TrayState::Idle) {
            tray = tray.icon(icon);
        }
    }

    #[cfg(not(windows))]
    {
        if let Some(icon) = app.default_window_icon().cloned() {
            tray = tray.icon(icon);
        }
    }

    tray.build(app)?;
    Ok(())
}
