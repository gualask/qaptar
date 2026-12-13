//! The choice of the app to record, for this session only.

use qaptar_core::recording::domain::AppSelector;

use super::RecordingHost;

pub fn open_app_picker<S: RecordingHost>(state: &mut S) {
    state.recording_mut().app_picker_open = true;
    refresh_apps(state);
}

pub fn close_app_picker<S: RecordingHost>(state: &mut S) {
    state.recording_mut().app_picker_open = false;
}

pub fn refresh_apps<S: RecordingHost>(state: &mut S) {
    let screen = state.recording_mut();
    let render_device_id = screen.render_device_id();
    match screen
        .system
        .list_apps(screen.apps_playing_only, render_device_id.as_deref())
    {
        Ok(apps) => screen.apps = apps,
        Err(error) => state.fail(error),
    }
}

pub fn toggle_apps_playing_only<S: RecordingHost>(state: &mut S) {
    let screen = state.recording_mut();
    screen.apps_playing_only = !screen.apps_playing_only;
    refresh_apps(state);
}

pub fn select_app<S: RecordingHost>(state: &mut S, app: AppSelector) {
    let screen = state.recording_mut();
    screen.selected_app = Some(app);
    screen.app_picker_open = false;
}
