use std::{path::PathBuf, sync::Arc, time::Duration};

use qaptar_core::recording::{
    LogLevel, RecordingOutcome, StartRecordingRequest, domain::CaptureMode,
};
use rune::Tx;

use super::{RecordingHost, messages};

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
    let prepared = window.clone();
    let started = window.clone();
    let finished = window.clone();
    let forced = window;
    let result = screen.recorder.start(StartRecordingRequest {
        profile: settings.profile,
        mode,
        mic_mode: settings.mic_mode,
        output_dir: settings.output_dir,
        render_device_id,
        on_prepared: Some(Arc::new(move || {
            prepared.update(|state: &mut S, _| sync(state))
        })),
        on_started: Some(Arc::new(move |path| {
            started.update(move |state: &mut S, tx| recording_started(state, path, tx))
        })),
        on_finished: Some(Arc::new(move |outcome| {
            finished.update(move |state: &mut S, _| recording_finished(state, outcome))
        })),
        on_force_stopped: Some(Arc::new(move |partial_wav| {
            forced.update(move |state: &mut S, _| recording_force_stopped(state, partial_wav))
        })),
        on_level_meter: Some(screen.live.callback()),
    });
    sync(state);
    state.report(result);
    tx.wake_after(Duration::ZERO);
}

fn recording_started<S: RecordingHost>(state: &mut S, path: String, tx: &mut Tx) {
    state
        .recording()
        .recorder
        .append_log(LogLevel::Info, "Registrazione avviata", Some(path));
    sync(state);
    tx.wake_after(Duration::ZERO);
}

fn recording_finished<S: RecordingHost>(state: &mut S, outcome: RecordingOutcome) {
    let (level, text, path) = messages::outcome_entry(&outcome);
    state.recording().recorder.append_log(level, text, path);
    if let RecordingOutcome::Saved { path } = outcome {
        let path = PathBuf::from(path);
        state.recording_saved(&path);
        state.recording_mut().last_recording = Some(path);
    }
    recording_ended(state);
}

fn recording_force_stopped<S: RecordingHost>(state: &mut S, partial_wav: Option<String>) {
    if let Some(path) = partial_wav {
        let warning = messages::partial_wav_text(&path);
        state
            .recording()
            .recorder
            .append_log(LogLevel::Warn, warning.clone(), None);
        state.say(warning);
    }
    recording_ended(state);
}

/// Clears what the screen showed of the running capture.
fn recording_ended<S: RecordingHost>(state: &mut S) {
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
