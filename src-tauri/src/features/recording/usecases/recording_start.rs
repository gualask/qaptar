use std::sync::atomic::AtomicBool;

use crate::shared::error::{AppError, AppResult};
use crate::domain::CaptureMode;

#[cfg(windows)]
use crate::domain::AppSelection;

#[cfg(windows)]
const COMPONENT: &str = "recording_start";

#[cfg(windows)]
const COMPONENT_PER_APP: &str = "per_app";

#[cfg(not(windows))]
pub fn resolve_target_for_recording(
    mode: CaptureMode,
    _render_device_id: Option<&str>,
    _wait_for_audio: bool,
    _stop: &AtomicBool,
    _per_app_deps: &crate::features::recording::usecases::windows_per_app::Deps<'_>,
) -> AppResult<Option<CaptureMode>> {
    let _ = mode;
    Err(AppError::unsupported_platform("recording"))
}

#[cfg(windows)]
pub fn resolve_target_for_recording(
    mode: CaptureMode,
    render_device_id: Option<&str>,
    wait_for_audio: bool,
    stop: &AtomicBool,
    per_app_deps: &crate::features::recording::usecases::windows_per_app::Deps<'_>,
) -> AppResult<Option<CaptureMode>> {
    let wait_for_audio_s = wait_for_audio.to_string();
    crate::shared::diagnostic::debug_log::event(
        "debug",
        COMPONENT,
        "resolve_target_for_recording",
        &[("wait_for_audio", wait_for_audio_s.as_str())],
    );

    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(None);
    }

    match mode {
        CaptureMode::SystemMix => Ok(Some(CaptureMode::SystemMix)),
        CaptureMode::App { selected_app } => {
            let mut selection = selected_app.ok_or_else(|| {
                AppError::invalid_input("select an app (app capture) or switch to system-mix")
            })?;
            validate_selection(&selection)?;

            if selection.pid.is_none() {
                let pid = if wait_for_audio {
                    crate::shared::diagnostic::debug_log::event(
                        "debug",
                        COMPONENT_PER_APP,
                        "resolve_pid",
                        &[("mode", "wait_for_audio")],
                    );
                    crate::features::recording::usecases::windows_per_app::resolve_windows_per_app_pid_wait_for_audio(
                        per_app_deps,
                        &selection,
                        render_device_id,
                        stop,
                    )?
                } else {
                    crate::shared::diagnostic::debug_log::event(
                        "debug",
                        COMPONENT_PER_APP,
                        "resolve_pid",
                        &[("mode", "no_wait")],
                    );
                    Some(
                        crate::features::recording::usecases::windows_per_app::resolve_windows_per_app_pid(
                            per_app_deps,
                            &selection,
                        )?,
                    )
                };

                let Some(pid) = pid else {
                    return Ok(None);
                };
                let pid_s = pid.to_string();
                crate::shared::diagnostic::debug_log::event(
                    "debug",
                    COMPONENT_PER_APP,
                    "resolved_pid",
                    &[("pid", pid_s.as_str())],
                );
                selection.pid = Some(pid);
            }

            Ok(Some(CaptureMode::App {
                selected_app: Some(selection),
            }))
        }
    }
}

#[cfg(windows)]
fn validate_selection(selection: &AppSelection) -> AppResult<()> {
    if selection.pid.is_none() && selection.exe_path.is_none() && selection.name.is_none() {
        return Err(AppError::invalid_input(
            "select an app (app capture) or switch to system-mix",
        ));
    }
    Ok(())
}
