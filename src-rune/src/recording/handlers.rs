use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use qaptar_core::{
    recording::{
        LogLevel, RecordingState, StartRecordingRequest,
        domain::{AppSelector, AudioProfile, CaptureMode, MicMode},
    },
    shared::kernel::diagnostic::debug_log,
};
use rune::{FileDialogOptions, Tx};

use super::{RecordingHost, messages};
use crate::ui::Confirmation;

pub fn start<S: RecordingHost>(state: &mut S, tx: &mut Tx) {
    if state.recording().active() || !state.recording().can_record() {
        return;
    }
    let (Some(preferences), Some(window)) = (state.recording().preferences.clone(), state.handle())
    else {
        return;
    };
    let settings = preferences.get();
    let screen = state.recording_mut();
    let mode = screen.capture_mode();
    let render_device_id = screen.render_device_id();
    screen.recording_app = match &mode {
        CaptureMode::App {
            selected_app: Some(app),
        } => Some(app.display()),
        _ => None,
    };
    screen.live.reset();
    screen.recorder.set_meter_enabled(true);
    let started = window.clone();
    let finished = window.clone();
    let forced = window;
    let result = screen.recorder.start(StartRecordingRequest {
        profile: settings.profile,
        mode: mode.clone(),
        mic_mode: settings.mic_mode,
        output_dir: settings.output_dir,
        filestamp: None,
        render_device_id: render_device_id.clone(),
        on_started: Some(Arc::new(move |path| {
            started.update(move |state: &mut S, tx| {
                state.recording().recorder.append_log(
                    LogLevel::Info,
                    "Registrazione avviata",
                    Some(path),
                );
                sync(state);
                tx.wake_after(Duration::ZERO);
            })
        })),
        on_finished: Some(Arc::new(move |status, _, path| {
            finished.update(move |state: &mut S, _| recording_finished(state, status, path))
        })),
        on_force_stopped: Some(Arc::new(move |outcome| {
            forced.update(move |state: &mut S, _| {
                if let Some(path) = outcome.partial_wav {
                    let warning = messages::partial_wav_text(&path);
                    state
                        .recording()
                        .recorder
                        .append_log(LogLevel::Warn, warning.clone(), None);
                    state.say(warning);
                }
                let screen = state.recording_mut();
                screen.live.reset();
                screen.recording_app = None;
                sync(state);
            })
        })),
        on_level_meter: Some(screen.live.callback()),
    });
    if let Ok(path) = &result {
        let mic_mode = settings.mic_mode.effective_for(&mode);
        for line in
            screen
                .diagnostics
                .probe_startup_formats(&mode, mic_mode, render_device_id.as_deref())
        {
            screen
                .recorder
                .append_log(LogLevel::Info, line, Some(path.clone()));
        }
    }
    sync(state);
    state.report(result.map(|_| ()));
    tx.wake_after(Duration::ZERO);
}

fn recording_finished<S: RecordingHost>(state: &mut S, status: RecordingState, path: String) {
    match status {
        RecordingState::Idle => {
            state.recording().recorder.append_log(
                LogLevel::Info,
                "WAV salvato",
                Some(path.clone()),
            );
            let path = PathBuf::from(path);
            state.recording_saved(&path);
            state.recording_mut().last_recording = Some(path);
        }
        RecordingState::Error { failure } => {
            state.recording().recorder.append_log(
                LogLevel::Error,
                messages::failure_text(&failure),
                Some(path),
            );
        }
        _ => {}
    }
    let screen = state.recording_mut();
    screen.live.reset();
    screen.recording_app = None;
    sync(state);
}

/// Reads the recorder's state into the screen and tells the app.
fn sync<S: RecordingHost>(state: &mut S) {
    let screen = state.recording_mut();
    screen.state = screen.recorder.state();
    state.recording_changed();
}

pub fn stop<S: RecordingHost>(state: &mut S, _: &mut Tx) {
    let result = state.recording().recorder.stop();
    sync(state);
    if result.is_ok() {
        state
            .recording()
            .recorder
            .append_log(LogLevel::Info, "Stop richiesto", None);
    }
    state.report(result);
}

pub fn reset<S: RecordingHost>(state: &mut S, _: &mut Tx) {
    if state.recording().active() {
        return;
    }
    let result = state.recording().recorder.reset();
    if result.is_ok() {
        state
            .recording()
            .recorder
            .append_log(LogLevel::Info, "Registrazione azzerata", None);
    }
    sync(state);
    state.report(result);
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

pub fn choose_output<S: RecordingHost>(state: &mut S, tx: &mut Tx) {
    tx.open_folder(
        FileDialogOptions {
            title: "Cartella delle registrazioni".into(),
            directory: Some(state.recording().recorder.output_dir()),
            ..Default::default()
        },
        |state: &mut S, answer, _| match answer {
            Ok(Some(path)) => {
                let result = state.recording().recorder.set_output_dir(&path);
                state.report(result);
            }
            Ok(None) => {}
            Err(error) => state.fail(error),
        },
    );
}

pub fn open_output<S: RecordingHost>(state: &mut S, tx: &mut Tx) {
    match state.recording().recorder.prepare_output_dir() {
        Ok(path) => {
            let result = tx.open_path(path);
            state.report(result);
        }
        Err(error) => state.fail(error),
    }
}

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

pub fn reveal_last<S: RecordingHost>(state: &mut S, tx: &mut Tx) {
    if let Some(path) = state.recording().last_recording.clone() {
        let result = tx.reveal_path(path);
        state.report(result);
    }
}

pub fn transcribe_last<S: RecordingHost>(state: &mut S, tx: &mut Tx) {
    if !state.can_transcribe() {
        return;
    }
    if let Some(path) = state.recording().last_recording.clone() {
        state.transcribe(path, tx);
    }
}

pub fn choose_wav_to_repair<S: RecordingHost>(_: &mut S, tx: &mut Tx) {
    tx.open_file(
        FileDialogOptions {
            title: "Scegli un WAV da riparare".into(),
            ..Default::default()
        }
        .filter("Audio WAV", &["wav"]),
        |state: &mut S, outcome, _| match outcome {
            Ok(Some(path)) => state.ask(Confirmation::new(
                format!(
                    "Riparare l’intestazione di questo file WAV sul posto?\n{}",
                    path.display()
                ),
                "Conferma operazione",
                move |state: &mut S, _| repair(state, &path),
            )),
            Ok(None) => {}
            Err(error) => state.fail(error),
        },
    );
}

fn repair<S: RecordingHost>(state: &mut S, path: &Path) {
    match state.recording().wav_tools.repair_in_place(path) {
        Ok(_) => state.say(format!("WAV riparato · {}", path.display())),
        Err(error) => state.fail(error),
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
        refresh_apps(state);
    }
}

pub fn refresh_apps<S: RecordingHost>(state: &mut S) {
    let screen = state.recording_mut();
    match screen.system.list_apps(screen.apps_playing_only) {
        Ok(apps) => screen.apps = apps,
        Err(error) => state.fail(error),
    }
}

pub fn toggle_apps_playing_only<S: RecordingHost>(state: &mut S, _: &mut Tx) {
    let screen = state.recording_mut();
    screen.apps_playing_only = !screen.apps_playing_only;
    refresh_apps(state);
}

pub fn select_app<S: RecordingHost>(state: &mut S, app: AppSelector) {
    state.recording_mut().selected_app = Some(app);
}

pub fn refresh_render_devices<S: RecordingHost>(state: &mut S) {
    let screen = state.recording_mut();
    if !screen.capabilities.output_device_choice {
        return;
    }
    match screen.system.list_render_devices() {
        Ok(devices) => screen.render_devices = devices,
        Err(error) => state.fail(error),
    }
}

/// `None` is the default output device.
pub fn set_render_device<S: RecordingHost>(state: &mut S, id: Option<String>) {
    if let Some(preferences) = state.recording().preferences.clone() {
        let result = preferences.set_render_device_id(id);
        state.report(result);
    }
}
