use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread;

use super::RecordingService;
use super::state::RecordingJob;
use crate::recording::application::ports::RecordToWavRequest;
use crate::recording::application::types::StartRecordingRequest;
use crate::recording::domain::RecordingControls;
use crate::recording::domain::naming::{
    is_valid_filestamp, recording_file_name, target_label, timestamp_yyyymmdd_hhmmss,
};
use crate::recording::domain::{CaptureMode, RecordingFailure, RecordingOutcome, RecordingState};
use crate::shared::kernel::error::{AppError, AppResult};

struct SessionConfig<'a> {
    job_id: u64,
    out_dir: &'a Path,
    label: &'a str,
    filestamp: &'a str,
    profile: &'a str,
    mic_mode: &'a str,
    wait_for_audio: bool,
    render_device_id: Option<&'a str>,
    mode: &'a crate::recording::domain::CaptureMode,
}

impl RecordingService {
    pub fn start(&self, req: StartRecordingRequest) -> AppResult<String> {
        let StartRecordingRequest {
            profile,
            mode,
            mic_mode,
            output_dir,
            filestamp,
            render_device_id,
            on_started,
            on_finished,
            on_force_stopped,
            on_level_meter,
        } = req;
        let mic_mode = mic_mode.effective_for(&mode);
        // An app may be silent when the recording starts: wait for its audio.
        let wait_for_audio = matches!(mode, CaptureMode::App { .. });

        let mut inner = self.inner.lock().unwrap();
        if inner.job.is_some() {
            return Err(AppError::busy("already recording"));
        }

        let out_dir = self
            .ports
            .output
            .prepare_dir(&self.output_dir_or_default(output_dir))?;
        let out_dir = out_dir.as_path();

        let job_id = inner.next_job_id;
        inner.next_job_id = inner.next_job_id.wrapping_add(1);

        let label = target_label(&mode);
        let ts = match filestamp {
            Some(value) if is_valid_filestamp(&value) => value,
            _ => timestamp_yyyymmdd_hhmmss(),
        };
        let path = self.free_recording_path(out_dir, &label, &ts);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_requested_by_user = Arc::new(AtomicBool::new(false));

        let path_string = path.display().to_string();
        crate::recording::application::DEBUG_LOG.start_session_for_wav(&path);
        write_session_config(SessionConfig {
            job_id,
            out_dir,
            label: &label,
            filestamp: &ts,
            profile: profile.as_str(),
            mic_mode: mic_mode.as_str(),
            wait_for_audio,
            render_device_id: render_device_id.as_deref(),
            mode: &mode,
        });
        inner.state = RecordingState::Starting {
            path: path_string.clone(),
        };
        inner.job = Some(RecordingJob {
            id: job_id,
            path: path_string.clone(),
            stop: stop.clone(),
            stop_requested_by_user: stop_requested_by_user.clone(),
            joiner: None,
            on_force_stopped,
        });

        let stop_in_thread = stop.clone();
        let meter_enabled_in_thread = Arc::clone(&self.meter_enabled);
        let render_gain_amp_bits_in_thread = Arc::clone(&self.render_gain_amp_bits);
        let mic_gain_amp_bits_in_thread = Arc::clone(&self.mic_gain_amp_bits);
        let path_in_thread = path.clone();
        let path_string_in_thread = path_string.clone();
        let profile_in_thread = profile;
        let mode_in_thread = mode;
        let mic_mode_in_thread = mic_mode;
        let render_device_id_in_thread = render_device_id.clone();
        let wait_for_audio_in_thread = wait_for_audio;
        let on_started_in_thread = on_started.clone();
        let inner_for_state = Arc::clone(&self.inner);
        let recorder_in_thread = Arc::clone(&self.ports.recorder);

        let processes_in_thread = Arc::clone(&self.ports.processes);
        let audio_sessions_in_thread = Arc::clone(&self.ports.audio_sessions);
        let process_loopback_in_thread = Arc::clone(&self.ports.process_loopback);
        let controls = RecordingControls {
            stop: stop_in_thread,
            meter_enabled: meter_enabled_in_thread,
            render_gain_amp_bits: render_gain_amp_bits_in_thread,
            mic_gain_amp_bits: mic_gain_amp_bits_in_thread,
            on_level_meter,
        };
        let recording_thread = thread::spawn(move || {
            let per_app_deps = crate::recording::application::capture_target::per_app::Deps {
                processes: processes_in_thread.as_ref(),
                audio_sessions: audio_sessions_in_thread.as_ref(),
                process_loopback: process_loopback_in_thread.as_ref(),
            };

            let resolved_target =
                match crate::recording::application::capture_target::resolve_target_for_recording(
                    mode_in_thread,
                    render_device_id_in_thread.as_deref(),
                    wait_for_audio_in_thread,
                    &controls.stop,
                    recorder_in_thread.as_ref(),
                    &per_app_deps,
                )? {
                    Some(t) => t,
                    None => return Ok(RecordingOutcome::StoppedBeforeCapture),
                };

            if controls.stop.load(std::sync::atomic::Ordering::Relaxed) {
                return Ok(RecordingOutcome::StoppedBeforeCapture);
            }

            {
                let mut inner = inner_for_state.lock().unwrap();
                let Some(job) = inner.job.as_ref() else {
                    return Ok(RecordingOutcome::StoppedBeforeCapture);
                };
                if job.id != job_id {
                    return Ok(RecordingOutcome::StoppedBeforeCapture);
                }
                if job.stop.load(std::sync::atomic::Ordering::SeqCst) {
                    return Ok(RecordingOutcome::StoppedBeforeCapture);
                }
                inner.state = RecordingState::Recording {
                    path: path_string_in_thread.clone(),
                    started_at_ms: crate::shared::kernel::logging::now_ms(),
                };
            }

            crate::recording::application::DEBUG_LOG.event(
                "info",
                "session",
                "capture started",
                &[],
            );
            if let Some(cb) = on_started_in_thread {
                cb(path_string_in_thread.clone());
            }

            recorder_in_thread
                .record_to_wav(RecordToWavRequest {
                    path: path_in_thread.as_path(),
                    profile: profile_in_thread,
                    mode: resolved_target.mode,
                    resolved_app_pid: resolved_target.resolved_app_pid,
                    mic_mode: mic_mode_in_thread,
                    render_device_id: render_device_id_in_thread.as_deref(),
                    controls: &controls,
                })
                .map(|()| RecordingOutcome::Saved)
        });

        let inner_for_joiner = Arc::clone(&self.inner);
        let path_for_joiner = path.clone();
        let on_finished_for_joiner = on_finished;
        let stop_requested_for_joiner = stop_requested_by_user.clone();

        let joiner = thread::spawn(move || {
            let result: AppResult<RecordingOutcome> = match recording_thread.join() {
                Ok(r) => r,
                Err(panic) => {
                    let msg = crate::shared::kernel::panic::panic_payload_to_string(&*panic);
                    if crate::shared::kernel::diagnostic::debug_log::is_enabled() {
                        crate::recording::application::DEBUG_LOG.event(
                            "error",
                            "panic",
                            "recording thread",
                            &[("message", msg.as_str())],
                        );
                    }
                    Err(AppError::infrastructure(
                        "recording thread",
                        format!("panicked: {msg}"),
                    ))
                }
            };

            let outcome = result.unwrap_or_else(|e| {
                RecordingOutcome::Failed(RecordingFailure::Capture(Arc::new(e)))
            });

            // A job taken by a force-stop has already ended its session.
            let stop_was_user = {
                let mut inner = inner_for_joiner.lock().unwrap();
                let Some(job) = inner.job.as_ref() else {
                    return;
                };
                if job.id != job_id {
                    return;
                }

                inner.job = None;
                inner.state = match &outcome {
                    RecordingOutcome::Failed(failure) => RecordingState::Error {
                        failure: failure.clone(),
                    },
                    RecordingOutcome::Saved | RecordingOutcome::StoppedBeforeCapture => {
                        RecordingState::Idle
                    }
                };
                stop_requested_for_joiner.load(std::sync::atomic::Ordering::Relaxed)
            };

            let error_text = match &outcome {
                RecordingOutcome::Failed(RecordingFailure::Capture(error)) => error.to_string(),
                RecordingOutcome::Failed(failure) => format!("{failure:?}"),
                _ => String::new(),
            };
            let (level, fields): (&str, &[(&str, &str)]) = match &outcome {
                RecordingOutcome::Saved => ("info", &[("outcome", "saved")]),
                RecordingOutcome::StoppedBeforeCapture => {
                    ("info", &[("outcome", "stopped_before_capture")])
                }
                RecordingOutcome::Failed(_) => {
                    ("error", &[("outcome", "error"), ("error", &error_text)])
                }
            };
            crate::recording::application::DEBUG_LOG.end_session_for_wav(
                &path_for_joiner,
                level,
                "finished",
                fields,
            );

            if let Some(cb) = on_finished_for_joiner {
                cb(
                    outcome,
                    stop_was_user,
                    path_for_joiner.display().to_string(),
                );
            }
        });

        inner.job.as_mut().expect("set above").joiner = Some(joiner);

        Ok(path.display().to_string())
    }
}

impl RecordingService {
    /// The first recording name no file uses yet in `out_dir`.
    fn free_recording_path(&self, out_dir: &Path, label: &str, ts: &str) -> PathBuf {
        std::iter::once(None)
            .chain((2u32..=999).map(Some))
            .map(|suffix| out_dir.join(recording_file_name(label, ts, suffix)))
            .find(|path| !self.ports.output.is_taken(path))
            .unwrap_or_else(|| {
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .subsec_nanos();
                out_dir.join(recording_file_name(label, ts, Some(nanos)))
            })
    }
}

fn write_session_config(config: SessionConfig<'_>) {
    let mut fields: Vec<(&'static str, String)> = Vec::with_capacity(16);
    fields.push(("job_id", config.job_id.to_string()));
    fields.push(("out_dir", config.out_dir.display().to_string()));
    fields.push(("label", config.label.to_string()));
    fields.push(("filestamp", config.filestamp.to_string()));
    fields.push(("profile", config.profile.to_string()));
    fields.push(("mic_mode", config.mic_mode.to_string()));
    fields.push(("wait_for_audio", config.wait_for_audio.to_string()));
    fields.push((
        "render_device_id",
        config.render_device_id.unwrap_or("<default>").to_string(),
    ));

    match config.mode {
        crate::recording::domain::CaptureMode::SystemMix => {
            fields.push(("target", "system_mix".to_string()));
        }
        crate::recording::domain::CaptureMode::App { selected_app } => {
            fields.push(("target", "app".to_string()));
            if let Some(selection) = selected_app {
                match selection {
                    crate::recording::domain::AppSelector::ByExePath { exe_path } => {
                        fields.push(("selector_type", "exe_path".to_string()));
                        fields.push(("selector_value", exe_path.to_string()));
                    }
                    crate::recording::domain::AppSelector::ByName { name } => {
                        fields.push(("selector_type", "name".to_string()));
                        fields.push(("selector_value", name.to_string()));
                    }
                }
            }
        }
    }

    let fields_ref: Vec<(&str, &str)> = fields.iter().map(|(k, v)| (*k, v.as_str())).collect();
    crate::recording::application::DEBUG_LOG.event("info", "session", "config", &fields_ref);
}
