//! What a recording job writes to its diagnostic log, in English.

use std::path::Path;

use super::job_runner::RecordingRun;
use crate::recording::application::DEBUG_LOG;
use crate::recording::domain::{AppSelector, CaptureMode, RecordingFailure, RecordingOutcome};
use crate::shared::kernel::diagnostic::debug_log;

pub(super) fn write_config(run: &RecordingRun, out_dir: &Path) {
    let mut fields = vec![
        ("job_id", run.job_id.to_string()),
        ("out_dir", out_dir.display().to_string()),
        ("label", run.label.clone()),
        ("filestamp", run.filestamp.clone()),
        ("profile", run.profile.as_str().to_string()),
        ("mic_mode", run.mic_mode.as_str().to_string()),
        ("wait_for_audio", run.waits_for_audio().to_string()),
        (
            "render_device_id",
            run.render_device_id
                .as_deref()
                .unwrap_or("<default>")
                .to_string(),
        ),
    ];
    fields.extend(
        target_fields(&run.mode)
            .into_iter()
            .map(|(key, value)| (key, value.to_string())),
    );
    let fields: Vec<(&str, &str)> = fields.iter().map(|(k, v)| (*k, v.as_str())).collect();
    DEBUG_LOG.event("info", "session", "config", &fields);
}

fn target_fields(mode: &CaptureMode) -> Vec<(&'static str, &str)> {
    match mode {
        CaptureMode::SystemMix => vec![("target", "system_mix")],
        CaptureMode::App { selected_app: None } => vec![("target", "app")],
        CaptureMode::App {
            selected_app: Some(AppSelector::ByExePath { exe_path }),
        } => vec![
            ("target", "app"),
            ("selector_type", "exe_path"),
            ("selector_value", exe_path),
        ],
        CaptureMode::App {
            selected_app: Some(AppSelector::ByName { name }),
        } => vec![
            ("target", "app"),
            ("selector_type", "name"),
            ("selector_value", name),
        ],
    }
}

/// Writes the device formats to the log of `wav`, even when its recording has
/// already failed: that is when they are needed.
pub(super) fn write_device_formats(run: &RecordingRun, wav: &str) {
    if !debug_log::is_enabled() {
        return;
    }
    let wav = wav.to_string();
    run.startup_probe
        .run(run.mic_mode, run.render_device_id.clone(), move |lines| {
            for line in lines {
                DEBUG_LOG.event_for_wav(&wav, "info", "startup_probe", line, &[]);
            }
        });
}

/// Writes how the job ended and closes the session of `wav`.
pub(super) fn end(wav: &str, outcome: &RecordingOutcome) {
    let end = |level, fields: &[(&str, &str)]| {
        DEBUG_LOG.end_session_for_wav(wav, level, "finished", fields);
    };
    match outcome {
        RecordingOutcome::Saved { .. } => end("info", &[("outcome", "saved")]),
        RecordingOutcome::StoppedBeforeCapture => {
            end("info", &[("outcome", "stopped_before_capture")]);
        }
        RecordingOutcome::Failed { failure, .. } => {
            let error = match failure {
                RecordingFailure::Capture(error) => error.to_string(),
                RecordingFailure::StopTimedOut => format!("{failure:?}"),
            };
            end("error", &[("outcome", "error"), ("error", &error)]);
        }
    }
}
