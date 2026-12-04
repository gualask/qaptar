pub mod live;
pub mod messages;

use std::{path::PathBuf, sync::Arc, time::Duration};

use qaptar_core::{
    recording::{LogLevel, RecordingState, StartRecordingRequest, domain::CaptureMode},
    shared::kernel::diagnostic::debug_log,
};
use rune::{FileDialogOptions, Tx};

use crate::{state::State, ui::errors::UserText};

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
        let started = window.clone();
        let finished = window.clone();
        let forced = window.clone();
        let path = state
            .recorder
            .start(StartRecordingRequest {
                profile: settings.profile,
                mode: CaptureMode::SystemMix,
                mic_mode: settings.mic_mode,
                output_dir: settings.output_dir,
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
                                if !state.transcribing() {
                                    state.select_wav(path.clone());
                                }
                                state.last_recording = Some(path);
                            }
                            RecordingState::Error { failure } => {
                                state.recorder.append_log(
                                    LogLevel::Error,
                                    messages::failure_text(&failure),
                                    Some(path),
                                );
                            }
                            _ => {}
                        }
                        state.live_recording.reset();
                        state.sync_recording();
                    })
                })),
                on_force_stopped: Some(Arc::new(move |outcome| {
                    forced.update(move |state, _| {
                        if let Some(path) = outcome.partial_wav {
                            let warning = messages::partial_wav_text(&path);
                            state
                                .recorder
                                .append_log(LogLevel::Warn, warning.clone(), None);
                            state.message = Some(warning);
                        }
                        state.live_recording.reset();
                        state.sync_recording();
                    })
                })),
                on_level_meter: Some(state.live_recording.callback()),
            })
            .map_err(|error| error.user_text())?;
        let mic_mode = settings.mic_mode.effective_for(&CaptureMode::SystemMix);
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
    }
    state.report(result);
}

pub fn reset(state: &mut State, _: &mut Tx) {
    if !state.recording_active() {
        let result = state.recorder.reset();
        if result.is_ok() {
            state
                .recorder
                .append_log(LogLevel::Info, "Registrazione azzerata", None);
        }
        state.sync_recording();
        state.report(result);
    }
}

pub fn toggle_debug_log(state: &mut State, _: &mut Tx) {
    let enabled = !debug_log::is_enabled();
    state.recorder.set_debug_log_enabled(enabled);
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
            directory: Some(state.recorder.output_dir()),
            ..Default::default()
        },
        |state: &mut State, answer, _| match answer {
            Ok(Some(path)) => {
                let result = state.recorder.set_output_dir(&path);
                state.report(result);
            }
            Ok(None) => {}
            Err(error) => state.fail(error),
        },
    );
}

pub fn open_output(state: &mut State, tx: &mut Tx) {
    let result = state
        .recorder
        .prepare_output_dir()
        .map_err(|error| error.user_text())
        .and_then(|path| tx.open_path(path).map_err(|error| error.user_text()));
    state.report(result);
}
