use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread;

use super::RecordingService;
use super::job_runner::{RecordingRun, capture_started, finalize_job};
use crate::recording::application::types::StartRecordingRequest;
use crate::recording::domain::RecordingControls;
use crate::recording::domain::naming::{target_label, timestamp_yyyymmdd_hhmmss};
use crate::shared::kernel::error::AppResult;

impl RecordingService {
    /// Starts the service's one job on its own thread; fails when a recording
    /// is already under way.
    pub fn start(&self, req: StartRecordingRequest) -> AppResult<()> {
        let stop = Arc::new(AtomicBool::new(false));
        let job_id = self
            .inner
            .lock()
            .unwrap()
            .open_job(Arc::clone(&stop), req.on_force_stopped)?;

        let shared = Arc::clone(&self.inner);
        let run = RecordingRun {
            job_id,
            shared: Arc::clone(&self.inner),
            ports: self.ports.clone(),
            startup_probe: self.startup_probe.clone(),
            output_dir: self.output_dir_or_default(req.output_dir),
            label: target_label(&req.mode),
            filestamp: timestamp_yyyymmdd_hhmmss(),
            profile: req.profile,
            mic_mode: req.mic_mode.effective_for(&req.mode),
            mode: req.mode,
            render_device_id: req.render_device_id,
            controls: RecordingControls {
                stop,
                meter_enabled: Arc::clone(&self.meter_enabled),
                render_gain_amp_bits: Arc::clone(&self.render_gain_amp_bits),
                mic_gain_amp_bits: Arc::clone(&self.mic_gain_amp_bits),
                on_level_meter: req.on_level_meter,
                on_started: Arc::new(move || capture_started(&shared, job_id, &req.on_started)),
            },
            on_prepared: req.on_prepared,
        };
        let recording_thread = thread::spawn(move || run.run());

        let shared = Arc::clone(&self.inner);
        let on_finished = req.on_finished;
        thread::spawn(move || finalize_job(&shared, job_id, recording_thread, on_finished));
        Ok(())
    }
}
