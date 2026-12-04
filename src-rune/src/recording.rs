pub mod live;

use std::{path::PathBuf, sync::Arc, time::Duration};

use qaptar_core::{
    recording::{
        LogLevel, RecordingState, StartRecordingRequest,
        domain::{CaptureMode, MicMode},
        infrastructure::output_dir::{normalize_dir_for_display, resolve_output_dir_or_default},
    },
    shared::kernel::diagnostic::debug_log,
};
use rune::{FileDialogOptions, Tx};

use crate::state::State;

pub fn start(state: &mut State, tx: &mut Tx) {
    if state.recording_active() {
        return;
    }
    let (Some(settings), Some(window)) = (&state.settings, &state.window) else {
        return;
    };
    let settings = settings.recording.get();
    state.live_recording.reset();
    state.recorder.set_meter_enabled(true);
    let result: Result<(), String> = (|| {
        let profile = settings.profile;
        let mic_mode = if settings.mic_mode == MicMode::Auto {
            MicMode::On
        } else {
            settings.mic_mode
        };
        let output = resolve_output_dir_or_default(settings.output_dir)
            .map_err(|error| error.to_string())?;
        let started = window.clone();
        let finished = window.clone();
        let path = state
            .recorder
            .start(
                output,
                StartRecordingRequest {
                    profile,
                    mode: CaptureMode::SystemMix,
                    mic_mode,
                    filestamp: None,
                    render_device_id: None,
                    wait_for_audio: false,
                    on_started: Some(Arc::new(move |path| {
                        started.update(move |state, tx| {
                            state.recorder.append_log(
                                LogLevel::Info,
                                "Registrazione avviata",
                                Some(path),
                            );
                            state.sync_recording();
                            tx.wake_after(Duration::ZERO);
                        })
                    })),
                    on_finished: Some(Arc::new(move |status, _, path| {
                        finished.update(move |state, _| {
                            match status {
                                RecordingState::Idle => {
                                    state.recorder.append_log(
                                        LogLevel::Info,
                                        "WAV salvato",
                                        Some(path.clone()),
                                    );
                                    let path = PathBuf::from(path);
                                    if !state.transcribing {
                                        state.select_wav(path.clone());
                                    }
                                    state.last_recording = Some(path);
                                }
                                RecordingState::Error { message } => {
                                    state
                                        .recorder
                                        .append_log(LogLevel::Error, message, Some(path));
                                }
                                _ => {}
                            }
                            state.live_recording.reset();
                            state.sync_recording();
                        })
                    })),
                    on_level_meter: Some(state.live_recording.callback()),
                },
            )
            .map_err(|error| error.to_string())?;
        for line in state
            .diagnostics
            .probe_startup_formats(&CaptureMode::SystemMix, mic_mode, None)
        {
            state
                .recorder
                .append_log(LogLevel::Info, line, Some(path.clone()));
        }
        Ok(())
    })();
    state.sync_recording();
    state.report(result);
    tx.wake_after(Duration::ZERO);
}

pub fn stop(state: &mut State, _: &mut Tx) {
    let result = state.recorder.stop();
    state.sync_recording();
    if result.is_ok() {
        state
            .recorder
            .append_log(LogLevel::Info, "Stop richiesto", None);
        if let (Some(job), Some(window)) = (state.recorder.active_stopping_job_id(), &state.window)
        {
            let window = window.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(8));
                window.update(move |state, _| {
                    match state.recorder.force_stop_if_still_stopping(job) {
                        Ok(Some(outcome)) => {
                            if let Some(warning) = outcome.warning {
                                state
                                    .recorder
                                    .append_log(LogLevel::Warn, warning.clone(), None);
                                state.message = Some(warning);
                            }
                            debug_log::stop_session();
                            state.live_recording.reset();
                            state.sync_recording();
                        }
                        Ok(None) => {}
                        Err(error) => state.message = Some(error.to_string()),
                    }
                });
            });
        }
    }
    state.report(result);
}

pub fn reset(state: &mut State, _: &mut Tx) {
    if !state.recording_active() {
        let result = state.recorder.reset().map(|_| ());
        state.sync_recording();
        state.report(result);
    }
}

pub fn toggle_debug_log(state: &mut State, _: &mut Tx) {
    let enabled = !debug_log::is_enabled();
    debug_log::set_enabled(enabled);
    if enabled
        && let RecordingState::Starting { path }
        | RecordingState::Recording { path, .. }
        | RecordingState::Stopping { path, .. } = &state.recording
    {
        debug_log::start_session_for_wav(path);
    }
    let status = if enabled {
        "Log diagnostico attivato"
    } else {
        "Log diagnostico disattivato"
    };
    state.recorder.append_log(LogLevel::Info, status, None);
    state.message = Some(status.into());
}

pub fn choose_output(state: &mut State, tx: &mut Tx) {
    tx.open_folder(
        FileDialogOptions {
            title: "Cartella delle registrazioni".into(),
            directory: state
                .settings
                .as_ref()
                .and_then(|settings| settings.recording.output_dir()),
            ..Default::default()
        },
        |state: &mut State, answer, _| match answer {
            Ok(Some(path)) => {
                if let Some(settings) = &state.settings {
                    let result = settings
                        .recording
                        .set_output_dir(Some(normalize_dir_for_display(path)));
                    state.report(result);
                }
            }
            Ok(None) => {}
            Err(error) => state.message = Some(error.to_string()),
        },
    );
}

pub fn open_output(state: &mut State, tx: &mut Tx) {
    let output = state
        .settings
        .as_ref()
        .and_then(|settings| settings.recording.output_dir());
    let result = resolve_output_dir_or_default(output)
        .map_err(|error| error.to_string())
        .and_then(|path| tx.open_path(path).map_err(|error| error.to_string()));
    state.report(result);
}
