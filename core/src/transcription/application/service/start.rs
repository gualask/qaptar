use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread;

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::service::state::TranscriptionJob;
use crate::transcription::application::types::{
    OnTranscriptionFinished, RestartOutcome, ResumeTranscriptionRequest, StartOutcome,
    StartTranscriptionRequest, TranscriptionState,
};
use crate::transcription::domain::{RunError, Transcript, checkpoint_is_recoverable};

use super::TranscriptionService;
use super::job_runner::{
    FinalizeJobCtx, RunWorkerMode, WorkerCallbacks, WorkerEnv, finalize_job, run_worker,
};
use super::models::JobModel;

impl TranscriptionService {
    /// Starts a run for the WAV, or returns the run it already has: a WAV
    /// keeps one checkpoint, resumed rather than started again.
    pub fn start(&self, req: StartTranscriptionRequest) -> AppResult<StartOutcome> {
        let StartTranscriptionRequest {
            wav_path,
            options: base_options,
            allow_model_download,
            on_started,
            on_progress,
            on_model_download,
            on_event,
            on_chunk,
            on_finished,
        } = req;

        if !self.ports.wav_source.is_file(&wav_path) {
            return Err(AppError::from_rule(RunError::WavMissing(wav_path)));
        }
        let run_state_path = self.ports.run_store.run_state_path(&wav_path)?;
        if self.ports.run_store.exists(&run_state_path) {
            return Ok(StartOutcome::Existing { run_state_path });
        }
        self.models
            .ensure_available(&base_options, allow_model_download)?;

        let wav_path_display = wav_path.display().to_string();
        let mode = RunWorkerMode::StartNew {
            wav_path,
            run_state_path: run_state_path.clone(),
            base_options,
        };
        let callbacks = WorkerCallbacks {
            on_started,
            on_progress,
            on_model_download,
            on_event,
            on_chunk,
        };
        self.launch(
            mode,
            wav_path_display,
            run_state_path.clone(),
            callbacks,
            allow_model_download,
            on_finished,
        )?;
        Ok(StartOutcome::Started { run_state_path })
    }

    /// Starts the WAV's run again when its checkpoint cannot be read: the
    /// broken files are archived first. A checkpoint that loads is kept.
    pub fn restart(
        &self,
        run_state_path: &Path,
        req: StartTranscriptionRequest,
    ) -> AppResult<RestartOutcome> {
        self.ensure_no_job()?;
        if self.ports.run_store.run_state_path(&req.wav_path)? != run_state_path {
            return Err(AppError::from_rule(RunError::CheckpointOfAnotherWav));
        }
        match self.ports.run_store.load(run_state_path) {
            Ok(_) => return Ok(RestartOutcome::Intact),
            Err(error) if checkpoint_is_recoverable(&error) => {}
            Err(error) => return Err(error),
        }
        self.models
            .ensure_available(&req.options, req.allow_model_download)?;
        let archive = self.ports.run_store.archive(run_state_path)?;
        self.start(req)?;
        Ok(RestartOutcome::Restarted { archive })
    }

    pub fn resume(&self, req: ResumeTranscriptionRequest) -> AppResult<()> {
        let ResumeTranscriptionRequest {
            run_state_path,
            allow_model_download,
            on_started,
            on_progress,
            on_model_download,
            on_event,
            on_chunk,
            on_finished,
        } = req;

        let wav_path = self.checked_run(&run_state_path, allow_model_download)?;
        let mode = RunWorkerMode::Resume {
            run_state_path: run_state_path.clone(),
        };
        let callbacks = WorkerCallbacks {
            on_started,
            on_progress,
            on_model_download,
            on_event,
            on_chunk,
        };
        self.launch(
            mode,
            wav_path,
            run_state_path,
            callbacks,
            allow_model_download,
            on_finished,
        )
    }

    /// Runs the job on a worker thread as the service's one job, and
    /// finalizes it once the worker ends; fails when a job is running.
    fn launch(
        &self,
        mode: RunWorkerMode,
        wav_path: String,
        run_state_path: PathBuf,
        callbacks: WorkerCallbacks,
        allow_download: bool,
        on_finished: Option<OnTranscriptionFinished>,
    ) -> AppResult<()> {
        let job_id = self.ensure_idle()?;
        let (stop, stop_requested_by_user) = self.init_running_job(job_id, wav_path.clone());
        let stop_honored = Arc::new(AtomicBool::new(false));
        let env = WorkerEnv {
            callbacks,
            ports: self.ports.clone(),
            model: JobModel {
                library: Arc::clone(&self.models),
                allow_download,
            },
        };
        let stop_for_worker = Arc::clone(&stop);
        let stop_honored_for_worker = Arc::clone(&stop_honored);
        let worker = thread::spawn(move || {
            run_worker(mode, env, &stop_for_worker, &stop_honored_for_worker)
        });

        self.spawn_joiner_with_finalize(
            worker,
            FinalizeJobCtx {
                job_id,
                stop_requested_by_user,
                stop_honored,
                run_state_path,
                wav_path,
            },
            on_finished,
        );
        Ok(())
    }

    fn checked_run(&self, run_state_path: &Path, allow_model_download: bool) -> AppResult<String> {
        let run = self.ports.run_store.load(run_state_path)?;
        self.models
            .ensure_available(&run.base_options, allow_model_download)?;
        Ok(run.wav.path)
    }

    fn init_running_job(
        &self,
        job_id: u64,
        wav_path: String,
    ) -> (Arc<AtomicBool>, Arc<AtomicBool>) {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_requested_by_user = Arc::new(AtomicBool::new(false));

        let mut inner = self.inner.lock().unwrap();
        inner.state = TranscriptionState::Running {
            wav_path,
            progress: Self::initial_progress(1),
            cancel_requested: false,
        };
        inner.job = Some(TranscriptionJob {
            id: job_id,
            stop: Arc::clone(&stop),
            stop_requested_by_user: Arc::clone(&stop_requested_by_user),
        });

        (stop, stop_requested_by_user)
    }

    fn spawn_joiner_with_finalize(
        &self,
        worker: thread::JoinHandle<AppResult<Transcript>>,
        ctx: FinalizeJobCtx,
        on_finished: Option<OnTranscriptionFinished>,
    ) {
        let inner_for_joiner = Arc::clone(&self.inner);
        thread::spawn(move || {
            let result = Self::join_worker(worker);
            finalize_job(&inner_for_joiner, ctx, result, on_finished);
        });
    }

    fn join_worker(worker: thread::JoinHandle<AppResult<Transcript>>) -> AppResult<Transcript> {
        match worker.join() {
            Ok(result) => result,
            Err(panic) => {
                let msg = crate::shared::kernel::panic::panic_payload_to_string(&*panic);
                if crate::shared::kernel::diagnostic::debug_log::is_enabled() {
                    crate::transcription::application::DEBUG_LOG.event(
                        "error",
                        "panic",
                        "transcription thread",
                        &[("message", msg.as_str())],
                    );
                }
                Err(AppError::infrastructure(
                    "transcription thread",
                    format!("panicked: {msg}"),
                ))
            }
        }
    }
}
