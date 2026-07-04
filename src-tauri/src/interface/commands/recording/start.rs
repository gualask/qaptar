use std::sync::Arc;

use serde::Deserialize;
use tauri::Manager;

use crate::features::recording::{
    DiagnosticsService, LogLevel, OnRecordingFinished, OnRecordingStarted, RecordingService,
    RecordingState, StartRecordingRequest,
};
use crate::interface::ui::events::emit_recording_state;

use super::super::common::parse_profile;
use super::super::ui_log::append_and_emit_log;
use super::formatting;

#[derive(Debug, Clone, Deserialize)]
pub struct RecordingStartArgs {
    pub profile: String,
    pub mode: crate::domain::CaptureMode,
    pub mic_mode: crate::domain::MicMode,
    pub filestamp: Option<String>,
    pub out_dir: Option<String>,
    pub render_device_id: Option<String>,
}

#[tauri::command]
pub fn recording_start(
    app: tauri::AppHandle,
    service: tauri::State<'_, RecordingService>,
    diagnostics: tauri::State<'_, DiagnosticsService>,
    args: RecordingStartArgs,
) -> std::result::Result<String, String> {
    let profile = parse_profile(&args.profile)?;

    let out_dir = crate::shared::paths::resolve_output_dir_or_default(args.out_dir)
        .map_err(|e| e.to_string())?;
    let wait_for_audio = matches!(args.mode, crate::domain::CaptureMode::App { .. });

    if let crate::domain::CaptureMode::App { selected_app } = &args.mode {
        let Some(sel) = selected_app else {
            return Err("select an app (app capture) or switch to system-mix".to_string());
        };
        crate::features::recording::usecases::recording_start::validate_app_selector_for_capture(
            sel,
        )
        .map_err(|e| e.to_string())?;
    }

    let mic_mode_effective = match (&args.mode, args.mic_mode) {
        (crate::domain::CaptureMode::SystemMix, crate::domain::MicMode::Auto) => {
            crate::domain::MicMode::On
        }
        _ => args.mic_mode,
    };

    let app_for_meter = app.clone();
    let on_level_meter: crate::domain::OnLevelMeter = Arc::new(move |sample| {
        crate::interface::ui::events::emit_level_meter(&app_for_meter, sample);
    });

    let app_for_finished = app.clone();
    let on_finished: OnRecordingFinished = Arc::new(move |state, stop_was_user, path| {
        let service = app_for_finished.state::<RecordingService>();
        match &state {
            RecordingState::Idle => {
                let msg = if stop_was_user {
                    "Recording stopped"
                } else {
                    "Recording stopped (auto)"
                };
                append_and_emit_log(
                    &app_for_finished,
                    &*service,
                    crate::interface::ui::events::emit_log_entry,
                    "recording",
                    LogLevel::Info,
                    msg,
                    Some(path),
                );
            }
            RecordingState::Starting { .. } => {}
            RecordingState::Stopping { .. } => {}
            RecordingState::Error { message } => {
                append_and_emit_log(
                    &app_for_finished,
                    &*service,
                    crate::interface::ui::events::emit_log_entry,
                    "recording",
                    LogLevel::Error,
                    message.clone(),
                    None,
                );
            }
            RecordingState::Recording { .. } => {}
        }

        emit_recording_state(&app_for_finished, state);
    });

    let app_for_started = app.clone();
    let on_started: OnRecordingStarted = Arc::new(move |path| {
        let service = app_for_started.state::<RecordingService>();
        append_and_emit_log(
            &app_for_started,
            &*service,
            crate::interface::ui::events::emit_log_entry,
            "recording",
            LogLevel::Info,
            "Recording started",
            Some(path),
        );
        emit_recording_state(&app_for_started, service.state());
    });

    let path = service
        .start(
            &out_dir,
            StartRecordingRequest {
                profile,
                mode: args.mode.clone(),
                mic_mode: mic_mode_effective,
                filestamp: args.filestamp,
                render_device_id: args.render_device_id.clone(),
                wait_for_audio,
                on_started: Some(on_started),
                on_finished: Some(on_finished),
                on_level_meter: Some(on_level_meter),
            },
        )
        .map_err(|e| e.to_string())?;

    service.clear_logs();
    emit_recording_state(&app, service.state());

    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_log_entry,
        "recording",
        LogLevel::Info,
        format!("Capture: {}", formatting::format_mode(&args.mode)),
        None,
    );

    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_log_entry,
        "recording",
        LogLevel::Info,
        format!("Output dir: {}", out_dir.display()),
        None,
    );

    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_log_entry,
        "recording",
        LogLevel::Info,
        match &args.render_device_id {
            None => "Output device: default".to_string(),
            Some(v) if v == "communications" => "Output device: default communications".to_string(),
            Some(v) => format!("Output device: {v}"),
        },
        None,
    );

    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_log_entry,
        "recording",
        LogLevel::Info,
        match (&args.mode, args.mic_mode) {
            (crate::domain::CaptureMode::SystemMix, crate::domain::MicMode::Auto) => {
                "Mic mode: auto → on (system-mix)".to_string()
            }
            (crate::domain::CaptureMode::App { .. }, crate::domain::MicMode::Auto) => {
                "Mic mode: auto (gated)".to_string()
            }
            _ => format!("Mic mode: {}", formatting::format_mic_mode(args.mic_mode)),
        },
        None,
    );

    for line in diagnostics.probe_startup_formats(
        &args.mode,
        mic_mode_effective,
        args.render_device_id.as_deref(),
    ) {
        append_and_emit_log(
            &app,
            &*service,
            crate::interface::ui::events::emit_log_entry,
            "recording",
            LogLevel::Info,
            line,
            None,
        );
    }

    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_log_entry,
        "recording",
        LogLevel::Info,
        if wait_for_audio {
            "Waiting for app audio…".to_string()
        } else {
            "Starting…".to_string()
        },
        None,
    );

    Ok(path)
}
