mod job_runner;
mod session_log;
mod start;
mod startup_probe;
mod state;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::recording::application::DEBUG_LOG;
use crate::recording::application::ports::RecordingPorts;
use crate::recording::application::preferences::RecordingPreferences;
use crate::recording::application::types::{CaptureCapabilities, LogEntry, LogLevel};
use crate::recording::domain::{
    AppSelector, CaptureMode, RecordingFailure, RecordingState, STOP_TIMEOUT,
};
use crate::shared::kernel::clock::now_ms;
use crate::shared::kernel::diagnostic::debug_log;
use crate::shared::kernel::error::AppResult;
use crate::shared::kernel::logging::AppLogStore;
use crate::shared::kernel::logging::{MAX_UI_LOG_ENTRIES, push_bounded};
use startup_probe::StartupProbe;
use state::Inner;

pub struct RecordingService {
    ports: RecordingPorts,
    startup_probe: StartupProbe,
    preferences: Option<Arc<RecordingPreferences>>,
    inner: Arc<Mutex<Inner>>,
    meter_enabled: Arc<AtomicBool>,
    render_gain_amp_bits: Arc<AtomicU32>,
    mic_gain_amp_bits: Arc<AtomicU32>,
    stop_timeout: Duration,
}

impl RecordingService {
    /// Without preferences, gains and the output folder are not saved.
    pub fn new(ports: RecordingPorts, preferences: Option<Arc<RecordingPreferences>>) -> Self {
        let service = Self {
            startup_probe: StartupProbe::new(Arc::clone(&ports.startup_probe)),
            ports,
            preferences,
            inner: Arc::new(Mutex::new(Inner::default())),
            meter_enabled: Arc::new(AtomicBool::new(false)),
            render_gain_amp_bits: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            mic_gain_amp_bits: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            stop_timeout: STOP_TIMEOUT,
        };
        service.apply_saved_gains();
        service
    }

    pub fn set_meter_enabled(&self, enabled: bool) {
        self.meter_enabled.store(enabled, Ordering::SeqCst);
    }

    /// Applies the gains to the running capture at once; `save` also keeps them
    /// for the next launches, as when the user releases the slider.
    pub fn set_gains_db(&self, render_gain_db: f32, mic_gain_db: f32, save: bool) -> AppResult<()> {
        self.apply_gains_db(render_gain_db, mic_gain_db);
        match (&self.preferences, save) {
            (Some(preferences), true) => preferences.set_gains_db(render_gain_db, mic_gain_db),
            _ => Ok(()),
        }
    }

    /// What this platform's capture offers.
    pub fn capabilities(&self) -> CaptureCapabilities {
        CaptureCapabilities {
            app_capture: self.ports.recorder.supports_app_capture(),
            output_device_choice: self.ports.recorder.supports_output_device_choice(),
        }
    }

    /// The saved capture mode as this platform records it: an app, with the
    /// one chosen for this session, only where apps can be recorded.
    pub fn capture_mode(&self, selected_app: Option<AppSelector>) -> CaptureMode {
        let saved = self
            .preferences
            .as_ref()
            .map(|preferences| preferences.get().capture_mode)
            .unwrap_or_default();
        match saved {
            CaptureMode::App { .. } if self.ports.recorder.supports_app_capture() => {
                CaptureMode::App { selected_app }
            }
            _ => CaptureMode::SystemMix,
        }
    }

    /// The saved output device, where the platform lets the user choose one.
    pub fn render_device_id(&self) -> Option<String> {
        if !self.ports.recorder.supports_output_device_choice() {
            return None;
        }
        self.preferences
            .as_ref()
            .and_then(|preferences| preferences.get().render_device_id)
    }

    /// The folder new recordings go to: the configured one, or the default.
    pub fn output_dir(&self) -> PathBuf {
        let configured = self.preferences.as_ref().and_then(|p| p.output_dir());
        self.output_dir_or_default(configured)
    }

    /// The output folder, created if missing.
    pub fn prepare_output_dir(&self) -> AppResult<PathBuf> {
        self.ports.output.prepare_dir(&self.output_dir())
    }

    pub fn set_output_dir(&self, dir: &Path) -> AppResult<()> {
        let dir = self.ports.output.prepare_dir(dir)?;
        match &self.preferences {
            Some(preferences) => preferences.set_output_dir(Some(dir)),
            None => Ok(()),
        }
    }

    /// Restores the default recording settings, live gains included.
    pub fn reset_preferences(&self) -> AppResult<()> {
        if let Some(preferences) = &self.preferences {
            preferences.reset()?;
        }
        self.apply_saved_gains();
        Ok(())
    }

    /// Turns the diagnostic log on or off, for transcription too; turned on
    /// during a job, it opens that job's file at once.
    pub fn set_debug_log_enabled(&self, enabled: bool) {
        debug_log::set_enabled(enabled);
    }

    fn output_dir_or_default(&self, configured: Option<PathBuf>) -> PathBuf {
        configured
            .filter(|dir| !dir.to_string_lossy().trim().is_empty())
            .unwrap_or_else(|| self.ports.output.default_dir())
    }

    fn apply_saved_gains(&self) {
        let (render, mic) = self
            .preferences
            .as_ref()
            .map(|p| p.gains_db())
            .unwrap_or_default();
        self.apply_gains_db(render, mic);
    }

    fn apply_gains_db(&self, render_gain_db: f32, mic_gain_db: f32) {
        self.render_gain_amp_bits
            .store(db_to_amp(render_gain_db).to_bits(), Ordering::SeqCst);
        self.mic_gain_amp_bits
            .store(db_to_amp(mic_gain_db).to_bits(), Ordering::SeqCst);
    }

    pub fn state(&self) -> RecordingState {
        self.inner.lock().unwrap().state.clone()
    }

    pub fn logs(&self) -> Vec<LogEntry> {
        self.inner.lock().unwrap().logs.clone()
    }

    pub fn clear_logs(&self) {
        self.inner.lock().unwrap().logs.clear();
    }

    pub fn append_log(
        &self,
        level: LogLevel,
        message: impl Into<String>,
        path: Option<String>,
    ) -> LogEntry {
        let message_string: String = message.into();
        let entry = LogEntry {
            ts_ms: now_ms(),
            level,
            message: message_string.clone(),
            path,
        };
        let mut inner = self.inner.lock().unwrap();
        push_bounded(&mut inner.logs, entry.clone(), MAX_UI_LOG_ENTRIES);
        entry
    }

    /// Asks the capture to stop and returns at once: the job reports its end
    /// when the WAV is closed.
    pub fn stop(&self) -> AppResult<()> {
        let mut inner = self.inner.lock().unwrap();
        let Some(job) = inner.job.as_ref() else {
            return Ok(());
        };
        if matches!(inner.state, RecordingState::Stopping) {
            return Ok(());
        }
        job.stop.store(true, Ordering::SeqCst);
        let job_id = job.id;
        // Under the lock the job cannot end, and so close its session, first.
        DEBUG_LOG.event("info", "session", "stop requested", &[]);
        inner.state = RecordingState::Stopping;
        drop(inner);

        // A capture that does not finish in time is force-stopped, so a stuck
        // audio device cannot keep the app recording.
        let shared = Arc::clone(&self.inner);
        let timeout = self.stop_timeout;
        std::thread::spawn(move || {
            std::thread::sleep(timeout);
            force_stop_if_still_stopping(&shared, job_id);
        });
        Ok(())
    }

    /// Force-stops any capture and clears the state and the log.
    pub fn reset(&self) -> AppResult<()> {
        let abandoned = {
            let mut inner = self.inner.lock().unwrap();
            inner.state = RecordingState::Idle;
            inner.logs.clear();
            inner.abandon_job()
        };
        if let Some(job) = abandoned {
            job.end_abandoned_session("force stopped");
        }
        Ok(())
    }
}

impl AppLogStore for RecordingService {
    fn append_log_entry(&self, level: LogLevel, message: String, path: Option<String>) -> LogEntry {
        self.append_log(level, message, path)
    }
}

fn db_to_amp(db: f32) -> f32 {
    if !db.is_finite() {
        return 1.0;
    }
    // Clamp to keep things sane and avoid extreme amplification.
    let db = db.clamp(-60.0, 24.0);
    10.0_f32.powf(db / 20.0)
}

fn force_stop_if_still_stopping(shared: &Mutex<Inner>, job_id: u64) {
    let job = {
        let mut inner = shared.lock().unwrap();
        if !inner.job.as_ref().is_some_and(|job| job.id == job_id) {
            return;
        }
        inner.state = RecordingState::Error {
            failure: RecordingFailure::StopTimedOut,
        };
        inner.abandon_job()
    };
    let Some(mut job) = job else {
        return;
    };
    // The log is next to the WAV, perhaps on the very disk the capture is
    // stuck on: the user is told first.
    if let Some(callback) = job.on_force_stopped.take() {
        callback(job.path.clone());
    }
    job.end_abandoned_session("stop timed out");
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::RecordingService;
    use crate::recording::application::ports::{
        AudioSessionsPort, ProcessLoopbackPort, ProcessesPort, RecordToWavRequest, RecorderPort,
        RecordingOutputPort, RecordingPorts, RecordingPreferencesPort, StartupProbePort,
    };
    use crate::recording::application::preferences::{RecordingPreferences, RecordingSettings};
    use crate::recording::application::types::StartRecordingRequest;
    use crate::recording::domain::{
        AppSelector, AudioProfile, CaptureMode, MicMode, ProcessInfo, RecordingFailure,
        RecordingOutcome, RecordingState,
    };
    use crate::shared::kernel::error::{AppError, AppResult};

    /// Records until released, ignoring stop requests, as a stuck device would.
    struct StuckRecorder {
        release: Arc<AtomicBool>,
        mic_modes: Arc<Mutex<Vec<MicMode>>>,
        /// Captures apps and lets the user choose the output device.
        windows_like: bool,
    }

    impl RecorderPort for StuckRecorder {
        fn supports_app_capture(&self) -> bool {
            self.windows_like
        }

        fn supports_output_device_choice(&self) -> bool {
            self.windows_like
        }

        fn record_to_wav(&self, req: RecordToWavRequest<'_>) -> AppResult<()> {
            self.mic_modes.lock().unwrap().push(req.mic_mode);
            while !self.release.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(())
        }
    }

    struct NoProcesses;

    impl ProcessesPort for NoProcesses {
        fn list_processes(&self) -> AppResult<Vec<ProcessInfo>> {
            Ok(Vec::new())
        }
    }

    impl AudioSessionsPort for NoProcesses {
        fn list_active_audio_session_pids(
            &self,
            _render_device_id: Option<&str>,
        ) -> AppResult<Vec<u32>> {
            Ok(Vec::new())
        }

        fn best_session_peak_pid(
            &self,
            _render_device_id: Option<&str>,
            _candidate_pids: &[u32],
        ) -> AppResult<Option<(u32, f32)>> {
            Ok(None)
        }
    }

    impl ProcessLoopbackPort for NoProcesses {
        fn probe_activation(&self, _pid: u32) -> AppResult<()> {
            Ok(())
        }
    }

    impl StartupProbePort for NoProcesses {
        fn probe_startup_formats(&self, _: MicMode, _: Option<&str>) -> Vec<String> {
            Vec::new()
        }
    }

    struct MemoryOutput;

    impl RecordingOutputPort for MemoryOutput {
        fn default_dir(&self) -> PathBuf {
            PathBuf::from("out")
        }

        fn prepare_dir(&self, dir: &Path) -> AppResult<PathBuf> {
            Ok(dir.to_path_buf())
        }

        fn is_taken(&self, _path: &Path) -> bool {
            false
        }
    }

    struct SavedSettings(Mutex<RecordingSettings>);

    impl RecordingPreferencesPort for SavedSettings {
        fn load(&self) -> RecordingSettings {
            self.0.lock().unwrap().clone()
        }

        fn save(&self, settings: &RecordingSettings) -> AppResult<()> {
            *self.0.lock().unwrap() = settings.clone();
            Ok(())
        }
    }

    /// A service whose saved settings ask for an app capture from a chosen device.
    fn service_saved_for_app(windows_like: bool) -> RecordingService {
        let settings = RecordingSettings {
            capture_mode: CaptureMode::App { selected_app: None },
            render_device_id: Some("speakers".into()),
            ..RecordingSettings::default()
        };
        let preferences =
            RecordingPreferences::load(Arc::new(SavedSettings(Mutex::new(settings)))).unwrap();
        RecordingService::new(
            ports(
                &Arc::new(AtomicBool::new(true)),
                &Arc::default(),
                windows_like,
            ),
            Some(Arc::new(preferences)),
        )
    }

    fn ports(
        release: &Arc<AtomicBool>,
        mic_modes: &Arc<Mutex<Vec<MicMode>>>,
        windows_like: bool,
    ) -> RecordingPorts {
        RecordingPorts {
            recorder: Arc::new(StuckRecorder {
                release: Arc::clone(release),
                mic_modes: Arc::clone(mic_modes),
                windows_like,
            }),
            processes: Arc::new(NoProcesses),
            audio_sessions: Arc::new(NoProcesses),
            process_loopback: Arc::new(NoProcesses),
            output: Arc::new(MemoryOutput),
            startup_probe: Arc::new(NoProcesses),
        }
    }

    #[test]
    fn a_saved_app_capture_is_recorded_as_the_system_mix_where_apps_cannot_be() {
        let app = AppSelector::ByName {
            name: "Zoom.exe".into(),
        };

        let windows = service_saved_for_app(true);
        let other = service_saved_for_app(false);

        assert!(matches!(
            windows.capture_mode(Some(app.clone())),
            CaptureMode::App { selected_app: Some(selected) } if selected == app
        ));
        assert_eq!(windows.render_device_id().as_deref(), Some("speakers"));
        assert!(matches!(
            other.capture_mode(Some(app)),
            CaptureMode::SystemMix
        ));
        assert_eq!(other.render_device_id(), None);
    }

    fn service(
        release: &Arc<AtomicBool>,
        mic_modes: &Arc<Mutex<Vec<MicMode>>>,
    ) -> RecordingService {
        let mut service = RecordingService::new(ports(release, mic_modes, false), None);
        service.stop_timeout = Duration::from_millis(20);
        service
    }

    fn request(mic_mode: MicMode) -> StartRecordingRequest {
        StartRecordingRequest {
            profile: AudioProfile::Speech,
            mode: CaptureMode::SystemMix,
            mic_mode,
            output_dir: None,
            render_device_id: None,
            on_prepared: None,
            on_started: None,
            on_finished: None,
            on_force_stopped: None,
            on_level_meter: None,
        }
    }

    fn wait_until(mut done: impl FnMut() -> bool) {
        for _ in 0..500 {
            if done() {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("condition not reached");
    }

    #[test]
    fn a_folder_that_cannot_be_prepared_fails_without_a_wav_path() {
        struct MissingOutput;
        impl RecordingOutputPort for MissingOutput {
            fn default_dir(&self) -> PathBuf {
                PathBuf::from("out")
            }
            fn prepare_dir(&self, _: &Path) -> AppResult<PathBuf> {
                Err(AppError::infrastructure("folder", "offline"))
            }
            fn is_taken(&self, _: &Path) -> bool {
                panic!("a missing folder must not be searched for a filename")
            }
        }

        let modes = Arc::default();
        let mut deps = ports(&Arc::new(AtomicBool::new(true)), &modes, false);
        deps.output = Arc::new(MissingOutput);
        let recorder = RecordingService::new(deps, None);
        let (finished, outcome) = mpsc::channel();
        let mut req = request(MicMode::Off);
        req.on_prepared = Some(Arc::new(|| panic!("no folder was prepared")));
        req.on_finished = Some(Arc::new(move |outcome| finished.send(outcome).unwrap()));

        recorder.start(req).unwrap();
        assert!(matches!(
            outcome.recv_timeout(Duration::from_secs(2)).unwrap(),
            RecordingOutcome::Failed { path: None, .. }
        ));
        assert!(matches!(recorder.state(), RecordingState::Error { .. }));
        assert!(modes.lock().unwrap().is_empty());
    }

    #[test]
    fn a_stop_that_does_not_finish_in_time_is_force_stopped() {
        let release = Arc::new(AtomicBool::new(false));
        let mic_modes = Arc::new(Mutex::new(Vec::new()));
        let service = service(&release, &mic_modes);
        let (started_tx, started_rx) = mpsc::channel();
        let (forced_tx, forced_rx) = mpsc::channel();
        let mut req = request(MicMode::Off);
        req.on_started = Some(Arc::new(move |path| started_tx.send(path).unwrap()));
        req.on_force_stopped = Some(Arc::new(move |wav| forced_tx.send(wav).unwrap()));

        service.start(req).unwrap();
        let path = started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(service.state(), RecordingState::Recording { .. }));
        service.stop().unwrap();

        let partial_wav = forced_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(partial_wav, Some(path));
        assert!(matches!(
            service.state(),
            RecordingState::Error {
                failure: RecordingFailure::StopTimedOut
            }
        ));
        release.store(true, Ordering::SeqCst);
    }

    #[test]
    fn stop_during_folder_preparation_prevents_late_capture() {
        struct SlowOutput {
            entered: mpsc::Sender<()>,
            resume: Mutex<mpsc::Receiver<()>>,
        }
        impl RecordingOutputPort for SlowOutput {
            fn default_dir(&self) -> PathBuf {
                PathBuf::from("out")
            }
            fn prepare_dir(&self, dir: &Path) -> AppResult<PathBuf> {
                self.entered.send(()).unwrap();
                self.resume
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(3))
                    .unwrap();
                Ok(dir.to_owned())
            }
            fn is_taken(&self, _: &Path) -> bool {
                panic!("cancelled preparation must not search for a filename")
            }
        }

        let (entered, waiting) = mpsc::channel();
        let (resume, paused) = mpsc::channel();
        let modes = Arc::default();
        let mut deps = ports(&Arc::new(AtomicBool::new(true)), &modes, true);
        deps.output = Arc::new(SlowOutput {
            entered,
            resume: Mutex::new(paused),
        });
        let recorder = RecordingService::new(deps, None);
        let (finished, result) = mpsc::channel();
        let mut req = request(MicMode::Auto);
        req.on_finished = Some(Arc::new(move |outcome| finished.send(outcome).unwrap()));

        recorder.start(req).unwrap();
        waiting.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(recorder.state(), RecordingState::Preparing));
        assert!(recorder.start(request(MicMode::Off)).is_err());
        recorder.stop().unwrap();
        assert!(matches!(recorder.state(), RecordingState::Stopping));
        resume.send(()).unwrap();
        assert!(matches!(
            result.recv_timeout(Duration::from_secs(2)).unwrap(),
            RecordingOutcome::StoppedBeforeCapture
        ));
        assert!(modes.lock().unwrap().is_empty());
        assert!(matches!(recorder.state(), RecordingState::Idle));
    }

    #[test]
    fn a_stop_while_waiting_for_the_app_audio_saves_no_wav() {
        let release = Arc::new(AtomicBool::new(true));
        let mic_modes = Arc::new(Mutex::new(Vec::new()));
        let service = RecordingService::new(ports(&release, &mic_modes, true), None);
        let (finished_tx, finished_rx) = mpsc::channel();
        let mut req = request(MicMode::Off);
        req.mode = CaptureMode::App {
            selected_app: Some(AppSelector::ByName {
                name: "Zoom.exe".into(),
            }),
        };
        req.on_finished = Some(Arc::new(move |outcome| finished_tx.send(outcome).unwrap()));
        let (prepared_tx, prepared_rx) = mpsc::channel();
        req.on_prepared = Some(Arc::new(move || prepared_tx.send(()).unwrap()));

        service.start(req).unwrap();
        prepared_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(service.state(), RecordingState::Starting));
        service.stop().unwrap();

        let outcome = finished_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(outcome, RecordingOutcome::StoppedBeforeCapture));
        assert!(matches!(service.state(), RecordingState::Idle));
        assert!(mic_modes.lock().unwrap().is_empty());
    }

    #[test]
    fn auto_microphone_records_as_on_in_system_mix() {
        let release = Arc::new(AtomicBool::new(true));
        let mic_modes = Arc::new(Mutex::new(Vec::new()));
        let service = service(&release, &mic_modes);

        service.start(request(MicMode::Auto)).unwrap();

        wait_until(|| !mic_modes.lock().unwrap().is_empty());
        assert_eq!(*mic_modes.lock().unwrap(), vec![MicMode::On]);
    }
}
