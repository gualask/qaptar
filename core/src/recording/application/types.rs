use std::path::PathBuf;
use std::sync::Arc;

use crate::recording::domain::{
    AudioProfile, CaptureMode, MicMode, OnLevelMeter, RecordingOutcome, RecordingState,
};
pub use crate::shared::kernel::logging::{LogEntry, LogLevel};

pub type OnRecordingStarted = Arc<dyn Fn(String) + Send + Sync + 'static>;
/// Called with how the job ended, whether the user asked for the stop, and the WAV path.
pub type OnRecordingFinished = Arc<dyn Fn(RecordingOutcome, bool, String) + Send + Sync + 'static>;
/// Called when a stop did not finish within `STOP_TIMEOUT` and the recording was force-stopped.
pub type OnRecordingForceStopped = Arc<dyn Fn(ForceStopOutcome) + Send + Sync + 'static>;

pub struct ForceStopOutcome {
    pub state: RecordingState,
    /// The WAV the stopped capture was writing, left unfinalized: the app
    /// needs a restart to release the audio device.
    pub partial_wav: Option<String>,
}

/// What the platform's capture offers beyond the system mix.
#[derive(Debug, Clone, Copy, Default)]
pub struct CaptureCapabilities {
    /// Recording one app, with the microphone mode `Auto` that follows it.
    pub app_capture: bool,
    /// Choosing the output device the system mix is taken from.
    pub output_device_choice: bool,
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
    pub on_started: Option<OnRecordingStarted>,
    pub on_finished: Option<OnRecordingFinished>,
    pub on_force_stopped: Option<OnRecordingForceStopped>,
    pub on_level_meter: Option<OnLevelMeter>,
}
