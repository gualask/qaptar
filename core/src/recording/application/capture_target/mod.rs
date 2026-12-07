pub(crate) mod per_app;
mod wait_for_audio;

use std::sync::atomic::AtomicBool;

use crate::recording::application::ports::RecorderPort;
use crate::recording::domain::{
    AppSelector, CaptureError, CaptureMode, validate_app_selector_for_capture,
};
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
    crate::recording::application::DEBUG_LOG.event(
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
        CaptureMode::App { selected_app } => resolve_app_target(
            selected_app,
            render_device_id,
            wait_for_audio,
            stop,
            recorder,
            per_app_deps,
        ),
    }
}

/// The process to capture for the selected app; `None` when the recording
/// stopped while waiting for the app's audio.
fn resolve_app_target(
    selected_app: Option<AppSelector>,
    render_device_id: Option<&str>,
    wait_for_audio: bool,
    stop: &AtomicBool,
    recorder: &dyn RecorderPort,
    per_app_deps: &per_app::Deps<'_>,
) -> AppResult<Option<ResolvedCaptureTarget>> {
    if !recorder.supports_app_capture() {
        return Err(AppError::unsupported_platform("per-app recording"));
    }
    let selection = selected_app.ok_or_else(|| AppError::from_rule(CaptureError::NoAppSelected))?;
    validate_app_selector_for_capture(&selection)?;

    crate::recording::application::DEBUG_LOG.event(
        "debug",
        COMPONENT_PER_APP,
        "resolve_pid",
        &[(
            "mode",
            if wait_for_audio {
                "wait_for_audio"
            } else {
                "no_wait"
            },
        )],
    );
    let pid = if wait_for_audio {
        per_app::resolve_per_app_pid_wait_for_audio(
            per_app_deps,
            &selection,
            render_device_id,
            stop,
        )?
    } else {
        Some(per_app::resolve_per_app_pid(
            per_app_deps,
            &selection,
            render_device_id,
        )?)
    };
    let Some(pid) = pid else {
        return Ok(None);
    };
    let pid_s = pid.to_string();
    crate::recording::application::DEBUG_LOG.event(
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    use super::{ResolvedCaptureTarget, resolve_target_for_recording};
    use crate::recording::application::capture_target::per_app::Deps;
    use crate::recording::application::ports::{
        AudioSessionsPort, ProcessLoopbackPort, ProcessesPort, RecordToWavRequest, RecorderPort,
    };
    use crate::recording::domain::ProcessInfo;
    use crate::recording::domain::{AppSelector, CaptureError, CaptureMode};
    use crate::shared::kernel::error::{AppError, AppResult};

    struct Recorder {
        app_capture: bool,
    }

    impl RecorderPort for Recorder {
        fn supports_app_capture(&self) -> bool {
            self.app_capture
        }

        fn supports_output_device_choice(&self) -> bool {
            false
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
        fn list_active_audio_session_pids(
            &self,
            _render_device_id: Option<&str>,
        ) -> AppResult<Vec<u32>> {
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

        assert_eq!(
            result
                .err()
                .and_then(|error| error.rule::<CaptureError>().cloned()),
            Some(CaptureError::AppNotRunning)
        );
    }

    #[test]
    fn a_requested_stop_resolves_nothing() {
        let result = resolve(app("player.exe"), &Recorder { app_capture: true }, true);

        assert!(matches!(result, Ok(None)));
    }
}
