use std::path::PathBuf;
use std::sync::Arc;

use crate::recording::domain::{AudioProfile, CaptureMode, MicMode, OnLevelMeter, RecordingState};
pub use crate::shared::kernel::logging::{LogEntry, LogLevel};

pub type OnRecordingStarted = Arc<dyn Fn(String) + Send + Sync + 'static>;
pub type OnRecordingFinished = Arc<dyn Fn(RecordingState, bool, String) + Send + Sync + 'static>;
/// Called when a stop did not finish within `STOP_TIMEOUT` and the recording was force-stopped.
pub type OnRecordingForceStopped = Arc<dyn Fn(ForceStopOutcome) + Send + Sync + 'static>;

pub struct ForceStopOutcome {
    pub state: RecordingState,
    /// The WAV the stopped capture was writing: it may need a repair, and the
    /// app a restart to release the audio device.
    pub partial_wav: Option<String>,
}

pub struct StartRecordingRequest {
    pub profile: AudioProfile,
    pub mode: CaptureMode,
    /// The microphone mode the user chose; the service applies its effective value.
    pub mic_mode: MicMode,
    /// The configured folder; `None` records to the default one.
    pub output_dir: Option<PathBuf>,
    pub filestamp: Option<String>,
    pub render_device_id: Option<String>,
    pub wait_for_audio: bool,
    pub on_started: Option<OnRecordingStarted>,
    pub on_finished: Option<OnRecordingFinished>,
    pub on_force_stopped: Option<OnRecordingForceStopped>,
    pub on_level_meter: Option<OnLevelMeter>,
}
