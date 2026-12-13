//! What a recording leaves in its diagnostic log, read from the file. The log
//! is switched on for the whole process, hence a test binary of its own.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::Duration;

use qaptar_core::recording::application::ports::{
    AudioSessionsPort, ProcessLoopbackPort, ProcessesPort, RecordToWavRequest, RecorderPort,
    RecordingOutputPort, StartupProbePort,
};
use qaptar_core::recording::domain::{AudioProfile, CaptureMode, MicMode, ProcessInfo};
use qaptar_core::recording::{
    RecordingOutcome, RecordingPorts, RecordingService, StartRecordingRequest,
};
use qaptar_core::shared::kernel::error::{AppError, AppResult};

const TIMEOUT: Duration = Duration::from_secs(5);

/// One recording at a time writes to the process's log.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Tells that a step was reached, then holds it until the test lets it go on.
struct Pause {
    reached: mpsc::Sender<()>,
    resume: Mutex<mpsc::Receiver<()>>,
}

impl Pause {
    fn new() -> (Self, mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (reached, waiting) = mpsc::channel();
        let (go_on, resume) = mpsc::channel();
        let resume = Mutex::new(resume);
        (Self { reached, resume }, waiting, go_on)
    }

    fn hold(&self) {
        self.reached.send(()).unwrap();
        self.resume.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
    }
}

/// A platform whose capture fails at once.
#[derive(Default)]
struct FailingPlatform {
    dir: PathBuf,
    before_formats: Option<Pause>,
    before_name: Option<Pause>,
}

impl RecorderPort for FailingPlatform {
    fn supports_app_capture(&self) -> bool {
        false
    }

    fn supports_output_device_choice(&self) -> bool {
        false
    }

    fn record_to_wav(&self, _: RecordToWavRequest<'_>) -> AppResult<()> {
        Err(AppError::infrastructure("capture", "no device"))
    }
}

impl StartupProbePort for FailingPlatform {
    fn probe_startup_formats(&self, _: MicMode, _: Option<&str>) -> Vec<String> {
        if let Some(pause) = &self.before_formats {
            pause.hold();
        }
        vec!["render_mix_format: 48000 Hz".into()]
    }
}

impl RecordingOutputPort for FailingPlatform {
    fn default_dir(&self) -> PathBuf {
        self.dir.clone()
    }

    fn prepare_dir(&self, dir: &Path) -> AppResult<PathBuf> {
        std::fs::create_dir_all(dir).unwrap();
        Ok(dir.to_path_buf())
    }

    fn is_taken(&self, path: &Path) -> bool {
        if let Some(pause) = &self.before_name {
            pause.hold();
        }
        path.exists()
    }
}

impl ProcessesPort for FailingPlatform {
    fn list_processes(&self) -> AppResult<Vec<ProcessInfo>> {
        Ok(Vec::new())
    }
}

impl AudioSessionsPort for FailingPlatform {
    fn list_active_audio_session_pids(&self, _: Option<&str>) -> AppResult<Vec<u32>> {
        Ok(Vec::new())
    }

    fn best_session_peak_pid(&self, _: Option<&str>, _: &[u32]) -> AppResult<Option<(u32, f32)>> {
        Ok(None)
    }
}

impl ProcessLoopbackPort for FailingPlatform {
    fn probe_activation(&self, _: u32) -> AppResult<()> {
        Ok(())
    }
}

/// A recording under way with the log on, in a folder of its own.
struct LoggedRecording {
    service: RecordingService,
    outcome: mpsc::Receiver<RecordingOutcome>,
    dir: PathBuf,
    _alone: MutexGuard<'static, ()>,
}

impl LoggedRecording {
    fn start(name: &str, platform: FailingPlatform) -> Self {
        let alone = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("qaptar-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let platform = Arc::new(FailingPlatform {
            dir: dir.clone(),
            ..platform
        });
        let service = RecordingService::new(
            RecordingPorts {
                recorder: platform.clone(),
                processes: platform.clone(),
                audio_sessions: platform.clone(),
                process_loopback: platform.clone(),
                output: platform.clone(),
                startup_probe: platform,
            },
            None,
        );
        service.set_debug_log_enabled(true);
        let (finished, outcome) = mpsc::channel();
        service
            .start(StartRecordingRequest {
                profile: AudioProfile::Speech,
                mode: CaptureMode::SystemMix,
                mic_mode: MicMode::Off,
                output_dir: None,
                render_device_id: None,
                on_prepared: None,
                on_started: None,
                on_finished: Some(Arc::new(move |outcome| finished.send(outcome).unwrap())),
                on_force_stopped: None,
                on_level_meter: None,
            })
            .unwrap();
        Self {
            service,
            outcome,
            dir,
            _alone: alone,
        }
    }

    /// The log's lines from its closing one on, once it has `count` of them.
    fn lines_from_the_end(&self, count: usize) -> Vec<String> {
        for _ in 0..500 {
            let lines = self.read_log();
            let end = lines
                .iter()
                .position(|line| line.contains("msg=\"finished\""));
            if let Some(end) = end
                && lines.len() >= end + count
            {
                return lines[end..].to_vec();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the log never got there: {:#?}", self.read_log());
    }

    fn read_log(&self) -> Vec<String> {
        let log = std::fs::read_dir(&self.dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|ext| ext == "log"));
        log.map(|log| std::fs::read_to_string(log).unwrap())
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

impl Drop for LoggedRecording {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_capture_that_fails_at_once_still_leaves_the_device_formats_in_its_log() {
    let (before_formats, probing, read_formats) = Pause::new();
    let recording = LoggedRecording::start(
        "late-formats",
        FailingPlatform {
            before_formats: Some(before_formats),
            ..Default::default()
        },
    );

    probing.recv_timeout(TIMEOUT).unwrap();
    assert!(matches!(
        recording.outcome.recv_timeout(TIMEOUT).unwrap(),
        RecordingOutcome::Failed { path: Some(_), .. }
    ));
    read_formats.send(()).unwrap();

    let lines = recording.lines_from_the_end(2);
    assert!(lines[0].contains("outcome=\"error\""), "{lines:#?}");
    assert!(
        lines[1].contains("component=\"startup_probe\" msg=\"render_mix_format: 48000 Hz\""),
        "{lines:#?}"
    );
}

#[test]
fn a_stop_while_the_log_opens_still_closes_it() {
    let (before_name, naming, go_on) = Pause::new();
    let recording = LoggedRecording::start(
        "early-stop",
        FailingPlatform {
            before_name: Some(before_name),
            ..Default::default()
        },
    );

    naming.recv_timeout(TIMEOUT).unwrap();
    recording.service.stop().unwrap();
    go_on.send(()).unwrap();

    assert!(matches!(
        recording.outcome.recv_timeout(TIMEOUT).unwrap(),
        RecordingOutcome::StoppedBeforeCapture
    ));
    let lines = recording.lines_from_the_end(1);
    assert!(
        lines[0].contains("outcome=\"stopped_before_capture\""),
        "{lines:#?}"
    );
}
