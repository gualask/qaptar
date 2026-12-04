use std::sync::atomic::AtomicBool;

use crate::features::recording::domain::{AppSelector, CaptureMode};
use crate::features::recording::ports::RecorderPort;
use crate::features::recording::usecases::per_app;
use crate::shared::kernel::error::{AppError, AppResult};

const COMPONENT: &str = "recording_start";

const COMPONENT_PER_APP: &str = "per_app";

pub struct ResolvedCaptureTarget {
    pub mode: CaptureMode,
    pub resolved_app_pid: Option<u32>,
}

pub fn resolve_target_for_recording(
    mode: CaptureMode,
    render_device_id: Option<&str>,
    wait_for_audio: bool,
    stop: &AtomicBool,
    recorder: &dyn RecorderPort,
    per_app_deps: &per_app::Deps<'_>,
) -> AppResult<Option<ResolvedCaptureTarget>> {
    let wait_for_audio_s = wait_for_audio.to_string();
    crate::shared::kernel::diagnostic::debug_log::event(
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
            if !recorder.supports_app_capture() {
                return Err(AppError::unsupported_platform("per-app recording"));
            }
            let selection = selected_app.ok_or_else(|| {
                AppError::invalid_input("select an app (app capture) or switch to system-mix")
            })?;
            validate_app_selector_for_capture(&selection)?;

            let pid = if wait_for_audio {
                crate::shared::kernel::diagnostic::debug_log::event(
                    "debug",
                    COMPONENT_PER_APP,
                    "resolve_pid",
                    &[("mode", "wait_for_audio")],
                );
                per_app::resolve_per_app_pid_wait_for_audio(
                    per_app_deps,
                    &selection,
                    render_device_id,
                    stop,
                )?
            } else {
                crate::shared::kernel::diagnostic::debug_log::event(
                    "debug",
                    COMPONENT_PER_APP,
                    "resolve_pid",
                    &[("mode", "no_wait")],
                );
                Some(per_app::resolve_per_app_pid(per_app_deps, &selection)?)
            };

            let Some(pid) = pid else {
                return Ok(None);
            };
            let pid_s = pid.to_string();
            crate::shared::kernel::diagnostic::debug_log::event(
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

pub fn validate_app_selector_for_capture(selection: &AppSelector) -> AppResult<()> {
    match selection {
        AppSelector::ByExePath { exe_path } if !exe_path.trim().is_empty() => Ok(()),
        AppSelector::ByName { name } if !name.trim().is_empty() => Ok(()),
        _ => Err(AppError::invalid_input(
            "select an app (app capture) or switch to system-mix",
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    use super::{resolve_target_for_recording, ResolvedCaptureTarget};
    use crate::features::recording::domain::{AppSelector, CaptureMode};
    use crate::features::recording::dto::ProcessInfo;
    use crate::features::recording::ports::{
        AudioSessionsPort, ProcessLoopbackPort, ProcessesPort, RecordToWavRequest, RecorderPort,
    };
    use crate::features::recording::usecases::per_app::Deps;
    use crate::shared::kernel::error::{AppError, AppResult};

    struct Recorder {
        app_capture: bool,
    }

    impl RecorderPort for Recorder {
        fn supports_app_capture(&self) -> bool {
            self.app_capture
        }

        fn record_to_wav(&self, _req: RecordToWavRequest<'_>) -> AppResult<()> {
            unreachable!("target resolution never records")
        }
    }

    struct Processes(Vec<ProcessInfo>);

    impl ProcessesPort for Processes {
        fn list_processes(&self) -> AppResult<Vec<ProcessInfo>> {
            Ok(self.0.clone())
        }
    }

    struct Sessions(Vec<u32>);

    impl AudioSessionsPort for Sessions {
        fn list_active_audio_session_pids(&self) -> AppResult<Vec<u32>> {
            Ok(self.0.clone())
        }

        fn best_session_peak_pid(
            &self,
            _render_device_id: Option<&str>,
            _candidate_pids: &[u32],
        ) -> AppResult<Option<(u32, f32)>> {
            Ok(None)
        }
    }

    struct Loopback;

    impl ProcessLoopbackPort for Loopback {
        fn probe_activation(&self, _pid: u32, _timeout: Duration) -> AppResult<()> {
            Ok(())
        }
    }

    fn process(pid: u32, name: &str) -> ProcessInfo {
        ProcessInfo {
            pid,
            parent_pid: 0,
            name: name.to_string(),
            exe_path: None,
        }
    }

    fn app(name: &str) -> CaptureMode {
        CaptureMode::App {
            selected_app: Some(AppSelector::ByName {
                name: name.to_string(),
            }),
        }
    }

    fn resolve(
        mode: CaptureMode,
        recorder: &Recorder,
        stop: bool,
    ) -> AppResult<Option<ResolvedCaptureTarget>> {
        let processes = Processes(vec![process(10, "player.exe"), process(20, "player.exe")]);
        let sessions = Sessions(vec![20]);
        let deps = Deps {
            processes: &processes,
            audio_sessions: &sessions,
            process_loopback: &Loopback,
        };
        resolve_target_for_recording(mode, None, false, &AtomicBool::new(stop), recorder, &deps)
    }

    #[test]
    fn system_mix_resolves_without_a_pid() {
        let target = resolve(
            CaptureMode::SystemMix,
            &Recorder { app_capture: false },
            false,
        )
        .unwrap()
        .unwrap();

        assert!(matches!(target.mode, CaptureMode::SystemMix));
        assert_eq!(target.resolved_app_pid, None);
    }

    #[test]
    fn app_capture_is_refused_when_the_recorder_does_not_support_it() {
        let result = resolve(app("player.exe"), &Recorder { app_capture: false }, false);

        assert!(matches!(
            result,
            Err(AppError::UnsupportedPlatform {
                feature: "per-app recording"
            })
        ));
    }

    #[test]
    fn app_capture_prefers_the_candidate_with_an_active_audio_session() {
        let target = resolve(app("PLAYER.EXE"), &Recorder { app_capture: true }, false)
            .unwrap()
            .unwrap();

        assert_eq!(target.resolved_app_pid, Some(20));
    }

    #[test]
    fn app_capture_reports_an_app_that_is_not_running() {
        let result = resolve(app("missing.exe"), &Recorder { app_capture: true }, false);

        assert!(matches!(result, Err(AppError::NotFound { .. })));
    }

    #[test]
    fn a_requested_stop_resolves_nothing() {
        let result = resolve(app("player.exe"), &Recorder { app_capture: true }, true);

        assert!(matches!(result, Ok(None)));
    }
}
