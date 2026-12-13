//! The changes to the recording settings, saved as they are made.

use std::{path::PathBuf, sync::Arc};

use qaptar_core::{
    recording::{
        LogLevel,
        domain::{AudioProfile, CaptureMode, MicMode},
    },
    shared::kernel::diagnostic::debug_log,
};
use rune::{FileDialogOptions, Tx};

use super::{RecordingHost, app_picker_handlers::open_app_picker};

pub fn set_profile<S: RecordingHost>(state: &mut S, profile: AudioProfile) {
    if let Some(preferences) = state.recording().preferences.clone() {
        let result = preferences.set_profile(profile);
        state.report(result);
    }
}

pub fn set_mic<S: RecordingHost>(state: &mut S, mode: MicMode) {
    if let Some(preferences) = state.recording().preferences.clone() {
        let result = preferences.set_mic_mode(mode);
        state.report(result);
    }
}

/// Applies a gain while its slider moves; saves it when the slider is released.
pub fn change_gain<S: RecordingHost>(state: &mut S, channel: usize, value: f32, done: bool) {
    let screen = state.recording_mut();
    if screen.preferences.is_none() {
        return;
    }
    let mut gains = screen.gains();
    gains[channel] = value;
    let [output, mic] = gains;
    let result = screen.recorder.set_gains_db(output, mic, done);
    screen.pending_gains = (!done).then_some(gains);
    if done {
        state.report(result);
    }
}

/// Records the system mix, or one app; the app is chosen in the recording
/// panel.
pub fn set_capture_mode<S: RecordingHost>(state: &mut S, app: bool) {
    let Some(preferences) = state.recording().preferences.clone() else {
        return;
    };
    let mode = if app {
        CaptureMode::App { selected_app: None }
    } else {
        CaptureMode::SystemMix
    };
    let result = preferences.set_capture_mode(mode);
    state.report(result);
    if app {
        open_app_picker(state);
    }
}

/// `None` is the default output device.
pub fn set_render_device<S: RecordingHost>(state: &mut S, id: Option<String>) {
    if let Some(preferences) = state.recording().preferences.clone() {
        let result = preferences.set_render_device_id(id);
        state.report(result);
    }
}

pub fn refresh_render_devices<S: RecordingHost>(state: &mut S) {
    let screen = state.recording();
    if !screen.capabilities.output_device_choice {
        return;
    }
    let system = Arc::clone(&screen.system);
    state.background_last(
        |state| &mut state.recording_mut().devices_request,
        move || system.list_render_devices(),
        |state, devices, _| match devices {
            Ok(devices) => state.recording_mut().render_devices = Some(devices),
            Err(error) => state.fail(error),
        },
    );
}

pub fn choose_output<S: RecordingHost>(state: &mut S, tx: &mut Tx) {
    tx.open_folder(
        FileDialogOptions {
            title: "Cartella delle registrazioni".into(),
            directory: Some(state.recording().recorder.output_dir()),
            ..Default::default()
        },
        |state: &mut S, answer, _| match answer {
            Ok(Some(path)) => set_output(state, path),
            Ok(None) => {}
            Err(error) => state.fail(error),
        },
    );
}

fn set_output<S: RecordingHost>(state: &mut S, dir: PathBuf) {
    let recorder = Arc::clone(&state.recording().recorder);
    state.background_last(
        |state| &mut state.recording_mut().folder_request,
        move || recorder.set_output_dir(&dir),
        |state, result, _| state.report(result),
    );
}

pub fn open_output<S: RecordingHost>(state: &mut S, _: &mut Tx) {
    let recorder = Arc::clone(&state.recording().recorder);
    state.background(
        move || recorder.prepare_output_dir(),
        |state, dir, tx| match dir {
            Ok(dir) => {
                let result = tx.open_path(dir);
                state.report(result);
            }
            Err(error) => state.fail(error),
        },
    );
}

pub fn toggle_debug_log<S: RecordingHost>(state: &mut S, _: &mut Tx) {
    let enabled = !debug_log::is_enabled();
    state.recording().recorder.set_debug_log_enabled(enabled);
    let status = if enabled {
        "Log diagnostico attivato"
    } else {
        "Log diagnostico disattivato"
    };
    state
        .recording()
        .recorder
        .append_log(LogLevel::Info, status, None);
    state.say(status);
}
