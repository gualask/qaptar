use std::sync::atomic::AtomicBool;

use crate::domain::{AppSelector, CaptureMode};
use crate::shared::error::{AppError, AppResult};

#[cfg(windows)]
const COMPONENT: &str = "recording_start";

#[cfg(windows)]
const COMPONENT_PER_APP: &str = "per_app";

pub struct ResolvedCaptureTarget {
    pub mode: CaptureMode,
    pub resolved_app_pid: Option<u32>,
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn resolve_target_for_recording(
    mode: CaptureMode,
    _render_device_id: Option<&str>,
    _wait_for_audio: bool,
    _stop: &AtomicBool,
    _per_app_deps: &crate::features::recording::usecases::windows_per_app::Deps<'_>,
) -> AppResult<Option<ResolvedCaptureTarget>> {
    let _ = mode;
    Err(AppError::unsupported_platform("recording"))
}

#[cfg(target_os = "macos")]
pub fn resolve_target_for_recording(
    mode: CaptureMode,
    _render_device_id: Option<&str>,
    _wait_for_audio: bool,
    stop: &AtomicBool,
    _per_app_deps: &crate::features::recording::usecases::windows_per_app::Deps<'_>,
) -> AppResult<Option<ResolvedCaptureTarget>> {
    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(None);
    }

    match mode {
        CaptureMode::SystemMix => Ok(Some(ResolvedCaptureTarget {
            mode: CaptureMode::SystemMix,
            resolved_app_pid: None,
        })),
        CaptureMode::App { .. } => Err(AppError::unsupported_platform("macOS per-app recording")),
    }
}

#[cfg(windows)]
pub fn resolve_target_for_recording(
    mode: CaptureMode,
    render_device_id: Option<&str>,
    wait_for_audio: bool,
    stop: &AtomicBool,
    per_app_deps: &crate::features::recording::usecases::windows_per_app::Deps<'_>,
) -> AppResult<Option<ResolvedCaptureTarget>> {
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
        CaptureMode::SystemMix => Ok(Some(ResolvedCaptureTarget {
            mode: CaptureMode::SystemMix,
            resolved_app_pid: None,
        })),
        CaptureMode::App { selected_app } => {
            let selection = selected_app.ok_or_else(|| {
                AppError::invalid_input("select an app (app capture) or switch to system-mix")
            })?;
            validate_app_selector_for_capture(&selection)?;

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

            Ok(Some(ResolvedCaptureTarget {
                mode: CaptureMode::App {
                    selected_app: Some(selection),
                },
                resolved_app_pid: Some(pid),
            }))
        }
    }
}

pub(crate) fn validate_app_selector_for_capture(selection: &AppSelector) -> AppResult<()> {
    match selection {
        AppSelector::ByExePath { exe_path } if !exe_path.trim().is_empty() => Ok(()),
        AppSelector::ByName { name } if !name.trim().is_empty() => Ok(()),
        _ => Err(AppError::invalid_input(
            "select an app (app capture) or switch to system-mix",
        )),
    }
}
