use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::thread;

use crate::features::transcription::domain::Transcript;
use crate::features::transcription::state::TranscriptionJob;
use crate::features::transcription::types::{
    OnTranscriptionFinished, RedoChunkTranscriptionRequest, ResumeTranscriptionRequest,
    StartTranscriptionRequest, TranscriptionState,
};
use crate::shared::error::{AppError, AppResult};

use super::job_runner::{
    finalize_job, run_worker, wav_path_for_run_state, FinalizeJobCtx, RunWorkerMode,
    WorkerCallbacks, WorkerPorts,
};
use super::TranscriptionService;

impl TranscriptionService {
    pub fn start(&self, req: StartTranscriptionRequest) -> AppResult<()> {
        let StartTranscriptionRequest {
            wav_path,
            run_state_path,
            options,
            chunk_len_s,
            overlap_s,
            on_started,
            on_progress,
            on_model_download,
            on_log,
            on_chunk,
            on_finished,
        } = req;

        if !wav_path.is_file() {
            return Err(AppError::invalid_input(format!(
                "wav_path is not a file: {}",
                wav_path.display()
            )));
        }
        if run_state_path.is_file() {
            return Err(AppError::invalid_input(
                "a transcription run already exists for this WAV + options (use resume/redo)",
            ));
        }

        let job_id = self.ensure_idle()?;
        let wav_path_display = wav_path.display().to_string();
        let (stop, stop_requested_by_user) =
            self.init_running_job(job_id, wav_path_display.clone());
        let stop_honored = Arc::new(AtomicBool::new(false));

        let mode = RunWorkerMode::StartNew {
            wav_path,
            run_state_path: run_state_path.clone(),
            base_options: options,
            chunk_len_s,
            overlap_s,
        };
        let callbacks = WorkerCallbacks {
            on_started,
            on_progress,
            on_model_download,
            on_log,
            on_chunk,
        };
        let ports = self.worker_ports();
        let stop_for_worker = Arc::clone(&stop);
        let stop_honored_for_worker = Arc::clone(&stop_honored);
        let worker = thread::spawn(move || {
            run_worker(
                mode,
                callbacks,
                ports,
                &stop_for_worker,
                &stop_honored_for_worker,
            )
        });

        let joiner = self.spawn_joiner_with_finalize(
            worker,
            FinalizeJobCtx {
                job_id,
                stop_requested_by_user,
                stop_honored,
                run_state_path,
                wav_path: wav_path_display,
            },
            on_finished,
        );
        self.attach_joiner(joiner);
        Ok(())
    }

    pub fn resume(&self, req: ResumeTranscriptionRequest) -> AppResult<()> {
        let ResumeTranscriptionRequest {
            run_state_path,
            overrides,
            start_from_chunk,
            on_started,
            on_progress,
            on_model_download,
            on_log,
            on_chunk,
            on_finished,
        } = req;

        crate::features::transcription::usecases::validate_override_patch(&overrides)?;
        let job_id = self.ensure_idle()?;

        let wav_path = wav_path_for_run_state(&run_state_path)?;
        let (stop, stop_requested_by_user) = self.init_running_job(job_id, wav_path.clone());
        let stop_honored = Arc::new(AtomicBool::new(false));

        let mode = RunWorkerMode::Resume {
            run_state_path: run_state_path.clone(),
            overrides,
            start_from_chunk,
        };
        let callbacks = WorkerCallbacks {
            on_started,
            on_progress,
            on_model_download,
            on_log,
            on_chunk,
        };
        let ports = self.worker_ports();
        let stop_for_worker = Arc::clone(&stop);
        let stop_honored_for_worker = Arc::clone(&stop_honored);
        let worker = thread::spawn(move || {
            run_worker(
                mode,
                callbacks,
                ports,
                &stop_for_worker,
                &stop_honored_for_worker,
            )
        });

        let joiner = self.spawn_joiner_with_finalize(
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
        self.attach_joiner(joiner);
        Ok(())
    }

    pub fn redo_chunk(&self, req: RedoChunkTranscriptionRequest) -> AppResult<()> {
        let RedoChunkTranscriptionRequest {
            run_state_path,
            chunk_index,
            overrides,
            on_started,
            on_progress,
            on_model_download,
            on_log,
            on_chunk,
            on_finished,
        } = req;

        crate::features::transcription::usecases::validate_override_patch(&overrides)?;
        let job_id = self.ensure_idle()?;

        let wav_path = wav_path_for_run_state(&run_state_path)?;
        let (stop, stop_requested_by_user) = self.init_running_job(job_id, wav_path.clone());
        let stop_honored = Arc::new(AtomicBool::new(false));

        let mode = RunWorkerMode::RedoOne {
            run_state_path: run_state_path.clone(),
            chunk_index,
            overrides,
        };
        let callbacks = WorkerCallbacks {
            on_started,
            on_progress,
            on_model_download,
            on_log,
            on_chunk,
        };
        let ports = self.worker_ports();
        let stop_for_worker = Arc::clone(&stop);
        let stop_honored_for_worker = Arc::clone(&stop_honored);
        let worker = thread::spawn(move || {
            run_worker(
                mode,
                callbacks,
                ports,
                &stop_for_worker,
                &stop_honored_for_worker,
            )
        });

        let joiner = self.spawn_joiner_with_finalize(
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
        self.attach_joiner(joiner);
        Ok(())
    }

    fn worker_ports(&self) -> WorkerPorts {
        WorkerPorts {
            model_resolver: Arc::clone(&self.ports.model_resolver),
            engine: Arc::clone(&self.ports.engine),
        }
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
            joiner: None,
        });

        (stop, stop_requested_by_user)
    }

    fn spawn_joiner_with_finalize(
        &self,
        worker: thread::JoinHandle<AppResult<Transcript>>,
        ctx: FinalizeJobCtx,
        on_finished: Option<OnTranscriptionFinished>,
    ) -> thread::JoinHandle<()> {
        let inner_for_joiner = Arc::clone(&self.inner);
        thread::spawn(move || {
            let result = Self::join_worker(worker);
            finalize_job(&inner_for_joiner, ctx, result, on_finished);
        })
    }

    fn attach_joiner(&self, joiner: thread::JoinHandle<()>) {
        self.inner
            .lock()
            .unwrap()
            .job
            .as_mut()
            .expect("job set before attaching joiner")
            .joiner = Some(joiner);
    }

    fn join_worker(worker: thread::JoinHandle<AppResult<Transcript>>) -> AppResult<Transcript> {
        match worker.join() {
            Ok(result) => result,
            Err(panic) => {
                let msg = crate::shared::panic::panic_payload_to_string(&*panic);
                if crate::shared::diagnostic::debug_log::is_enabled() {
                    crate::shared::diagnostic::debug_log::event(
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
