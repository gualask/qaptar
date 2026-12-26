use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;

use super::session_log;
use super::startup_probe::StartupProbe;
use super::state::Inner;
use crate::recording::application::DEBUG_LOG;
use crate::recording::application::capture_target::{per_app, resolve_target_for_recording};
use crate::recording::application::ports::{
    RecordToWavRequest, RecordingOutputPort, RecordingPorts, ResolvedCaptureTarget,
};
use crate::recording::application::types::{
    OnRecordingFinished, OnRecordingPrepared, OnRecordingStarted,
};
use crate::recording::domain::naming::recording_file_name;
use crate::recording::domain::{
    AudioProfile, CaptureMode, MicMode, RecordingControls, RecordingFailure, RecordingOutcome,
    RecordingState,
};
use crate::shared::kernel::clock::now_ms;
use crate::shared::kernel::error::{AppError, AppResult};
use crate::shared::kernel::panic::panic_payload_to_string;

/// What a recording job works with, on its own thread.
pub(super) struct RecordingRun {
    pub(super) job_id: u64,
    pub(super) shared: Arc<Mutex<Inner>>,
    pub(super) ports: RecordingPorts,
    pub(super) startup_probe: StartupProbe,
    pub(super) output_dir: PathBuf,
    /// What the capture target is called in the WAV's name.
    pub(super) label: String,
    pub(super) filestamp: String,
    pub(super) profile: AudioProfile,
    pub(super) mode: CaptureMode,
    /// The effective mode, never the one the user chose.
    pub(super) mic_mode: MicMode,
    pub(super) render_device_id: Option<String>,
    pub(super) controls: RecordingControls,
    pub(super) on_prepared: Option<OnRecordingPrepared>,
}

impl RecordingRun {
    /// Records from the preparation of the folder to the closed WAV.
    pub(super) fn run(self) -> AppResult<RecordingOutcome> {
        let Some(path) = self.prepare_wav()? else {
            return Ok(RecordingOutcome::StoppedBeforeCapture);
        };
        let Some(target) = self.resolve_target()? else {
            return Ok(RecordingOutcome::StoppedBeforeCapture);
        };
        let wav = path.display().to_string();
        if self.controls.stop.load(Ordering::SeqCst) {
            return Ok(RecordingOutcome::StoppedBeforeCapture);
        }
        self.ports.recorder.record_to_wav(RecordToWavRequest {
            path: &path,
            profile: self.profile,
            target,
            mic_mode: self.mic_mode,
            render_device_id: self.render_device_id.as_deref(),
            controls: &self.controls,
        })?;
        Ok(RecordingOutcome::Saved { path: wav })
    }

    /// Prepares the folder, chooses the WAV and opens its log session; `None`
    /// when the job was stopped meanwhile.
    ///
    /// The folder may be on a remote disk, where each of these steps can
    /// block: none runs under the job lock, which the window also takes.
    fn prepare_wav(&self) -> AppResult<Option<PathBuf>> {
        let out_dir = self.ports.output.prepare_dir(&self.output_dir);
        if self.controls.stop.load(Ordering::SeqCst) {
            return Ok(None);
        }
        let out_dir = out_dir?;
        let path = free_recording_path(
            self.ports.output.as_ref(),
            &out_dir,
            &self.label,
            &self.filestamp,
        );
        let wav = path.display().to_string();

        // Until the job has its path, only this thread knows of the session.
        DEBUG_LOG.start_session_for_wav(&path);
        if !self.begin_starting(&wav) {
            session_log::end(&wav, &RecordingOutcome::StoppedBeforeCapture);
            return Ok(None);
        }
        session_log::write_config(self, &out_dir);
        session_log::write_device_formats(self, &wav);
        if let Some(cb) = &self.on_prepared {
            cb();
        }
        Ok(Some(path))
    }

    /// `false` when the job was stopped meanwhile.
    fn begin_starting(&self, wav: &str) -> bool {
        let mut inner = self.shared.lock().unwrap();
        let Some(job) = inner.running_job(self.job_id) else {
            return false;
        };
        job.path = Some(wav.to_string());
        inner.state = RecordingState::Starting;
        true
    }

    /// `None` when the job was stopped while waiting for the app's audio.
    fn resolve_target(&self) -> AppResult<Option<ResolvedCaptureTarget>> {
        resolve_target_for_recording(
            self.mode.clone(),
            self.render_device_id.as_deref(),
            self.waits_for_audio(),
            &self.controls.stop,
            self.ports.recorder.as_ref(),
            &per_app::Deps {
                processes: self.ports.processes.as_ref(),
                process_loopback: self.ports.process_loopback.as_deref(),
            },
        )
    }

    /// An app may be silent when the recording starts: wait for its audio.
    pub(super) fn waits_for_audio(&self) -> bool {
        matches!(self.mode, CaptureMode::App { .. })
    }
}

/// Signal the running job only when all requested streams have started. An
/// adapter that failed to start, or was stopped meanwhile, cannot start the timer.
pub(super) fn capture_started(
    shared: &Mutex<Inner>,
    job_id: u64,
    on_started: &Option<OnRecordingStarted>,
) {
    let path = {
        let mut inner = shared.lock().unwrap();
        if !matches!(inner.state, RecordingState::Starting) {
            return;
        }
        let Some(path) = inner.running_job(job_id).and_then(|job| job.path.clone()) else {
            return;
        };
        inner.state = RecordingState::Recording {
            started_at_ms: now_ms(),
        };
        path
    };
    DEBUG_LOG.event("info", "session", "capture started", &[]);
    if let Some(cb) = on_started {
        cb(path);
    }
}

/// The first recording name no file uses yet in `out_dir`.
fn free_recording_path(
    output: &dyn RecordingOutputPort,
    out_dir: &Path,
    label: &str,
    filestamp: &str,
) -> PathBuf {
    std::iter::once(None)
        .chain((2u32..=999).map(Some))
        .map(|suffix| out_dir.join(recording_file_name(label, filestamp, suffix)))
        .find(|path| !output.is_taken(path))
        .unwrap_or_else(|| {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_nanos();
            out_dir.join(recording_file_name(label, filestamp, Some(nanos)))
        })
}

/// Waits for the run to end, frees the service for the next job and reports
/// how this one went; an abandoned job has already been reported.
pub(super) fn finalize_job(
    shared: &Mutex<Inner>,
    job_id: u64,
    recording_thread: thread::JoinHandle<AppResult<RecordingOutcome>>,
    on_finished: Option<OnRecordingFinished>,
) {
    let result = joined(recording_thread);
    let Some((outcome, wav)) = close_job(shared, job_id, result) else {
        return;
    };
    if let Some(wav) = &wav {
        session_log::end(wav, &outcome);
    }
    if let Some(cb) = on_finished {
        cb(outcome);
    }
}

/// The run's result, with a panic as its error.
fn joined(
    recording_thread: thread::JoinHandle<AppResult<RecordingOutcome>>,
) -> AppResult<RecordingOutcome> {
    recording_thread.join().unwrap_or_else(|panic| {
        let msg = panic_payload_to_string(&*panic);
        DEBUG_LOG.event("error", "panic", "recording thread", &[("message", &msg)]);
        Err(AppError::infrastructure(
            "recording thread",
            format!("panicked: {msg}"),
        ))
    })
}

/// Takes the job out of the service, with its outcome and its WAV; `None`
/// when it was abandoned.
fn close_job(
    shared: &Mutex<Inner>,
    job_id: u64,
    result: AppResult<RecordingOutcome>,
) -> Option<(RecordingOutcome, Option<String>)> {
    let mut inner = shared.lock().unwrap();
    let job = inner.job.take_if(|job| job.id == job_id)?;
    let outcome = result.unwrap_or_else(|error| RecordingOutcome::Failed {
        failure: RecordingFailure::Capture(Arc::new(error)),
        path: job.path.clone(),
    });
    inner.state = match &outcome {
        RecordingOutcome::Failed { failure, .. } => RecordingState::Error {
            failure: failure.clone(),
        },
        RecordingOutcome::Saved { .. } | RecordingOutcome::StoppedBeforeCapture => {
            RecordingState::Idle
        }
    };
    Some((outcome, job.path))
}
