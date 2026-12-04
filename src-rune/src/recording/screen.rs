use std::{path::PathBuf, sync::Arc};

use qaptar_core::{
    recording::{
        CaptureCapabilities, DiagnosticsService, RecordingPreferences, RecordingService,
        RecordingState, SystemQueryService, WavToolsService,
        domain::{AppEntry, AppSelector, CaptureMode, RenderDeviceInfo},
    },
    shared::kernel::error::AppResult,
};
use rune::TextEdit;

use super::live::LiveRecording;

/// What the recording screen shows, and the services it drives.
pub struct RecordingScreen {
    pub recorder: RecordingService,
    pub system: SystemQueryService,
    pub capabilities: CaptureCapabilities,
    pub diagnostics: DiagnosticsService,
    pub wav_tools: WavToolsService,
    /// Missing when the profile could not be loaded: nothing can be recorded.
    pub preferences: Option<Arc<RecordingPreferences>>,
    pub state: RecordingState,
    pub live: LiveRecording,
    /// Gains being dragged: applied live, saved when the slider is released.
    pub pending_gains: Option<[f32; 2]>,
    pub last_recording: Option<PathBuf>,
    /// The app to record, for this session only: it is never saved.
    pub selected_app: Option<AppSelector>,
    /// The app the running capture records.
    pub recording_app: Option<String>,
    pub apps: Vec<AppEntry>,
    pub apps_playing_only: bool,
    pub app_query: TextEdit,
    pub render_devices: Vec<RenderDeviceInfo>,
}

impl RecordingScreen {
    pub fn new(
        recorder: RecordingService,
        system: SystemQueryService,
        diagnostics: DiagnosticsService,
        wav_tools: WavToolsService,
        preferences: Option<Arc<RecordingPreferences>>,
    ) -> Self {
        Self {
            capabilities: recorder.capabilities(),
            recorder,
            system,
            diagnostics,
            wav_tools,
            preferences,
            state: RecordingState::Idle,
            live: LiveRecording::default(),
            pending_gains: None,
            last_recording: None,
            selected_app: None,
            recording_app: None,
            apps: Vec::new(),
            apps_playing_only: true,
            app_query: TextEdit::default(),
            render_devices: Vec::new(),
        }
    }

    /// The saved capture mode, with the app chosen for this session.
    pub fn capture_mode(&self) -> CaptureMode {
        self.recorder.capture_mode(self.selected_app.clone())
    }

    pub fn render_device_id(&self) -> Option<String> {
        self.recorder.render_device_id()
    }

    /// A recording can start: an app capture needs its app.
    pub fn can_record(&self) -> bool {
        self.preferences.is_some()
            && !matches!(self.capture_mode(), CaptureMode::App { selected_app: None })
    }

    /// Starting, recording or saving the WAV.
    pub fn active(&self) -> bool {
        matches!(
            self.state,
            RecordingState::Starting { .. }
                | RecordingState::Recording { .. }
                | RecordingState::Stopping { .. }
        )
    }

    /// Output and microphone gains in dB, as the sliders show them.
    pub fn gains(&self) -> [f32; 2] {
        self.pending_gains.unwrap_or_else(|| {
            let (output, mic) = self
                .preferences
                .as_ref()
                .map(|preferences| preferences.gains_db())
                .unwrap_or_default();
            [output, mic]
        })
    }

    pub fn reset_preferences(&mut self) -> AppResult<()> {
        self.pending_gains = None;
        self.recorder.reset_preferences()
    }
}
