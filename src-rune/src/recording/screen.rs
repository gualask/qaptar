use std::{path::PathBuf, sync::Arc};

use qaptar_core::{
    recording::{
        CaptureCapabilities, RecordingPreferences, RecordingService, RecordingState,
        SystemQueryService,
        domain::{AppEntry, AppSelector, CaptureMode, MicMode, RenderDeviceInfo},
    },
    shared::kernel::error::AppResult,
};
use rune::TextEdit;

use super::live::LiveRecording;
use crate::ui::background::Requests;

/// What the recording screen shows, and the services it drives.
pub struct RecordingScreen {
    pub recorder: Arc<RecordingService>,
    pub system: Arc<SystemQueryService>,
    pub capabilities: CaptureCapabilities,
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
    pub apps_request: Requests,
    pub apps_playing_only: bool,
    pub app_query: TextEdit,
    /// The active output devices; `None` until they are first read.
    pub render_devices: Option<Vec<RenderDeviceInfo>>,
    pub devices_request: Requests,
    /// The change of the output folder: no recording starts meanwhile.
    pub folder_request: Requests,
    /// The settings menu that is open, by key.
    pub open_menu: Option<&'static str>,
    /// The dialog that picks the app to record is open.
    pub app_picker_open: bool,
}

impl RecordingScreen {
    pub fn new(
        recorder: RecordingService,
        system: SystemQueryService,
        preferences: Option<Arc<RecordingPreferences>>,
    ) -> Self {
        Self {
            capabilities: recorder.capabilities(),
            recorder: Arc::new(recorder),
            system: Arc::new(system),
            preferences,
            state: RecordingState::Idle,
            live: LiveRecording::default(),
            pending_gains: None,
            last_recording: None,
            selected_app: None,
            recording_app: None,
            apps: Vec::new(),
            apps_request: Requests::default(),
            apps_playing_only: true,
            app_query: TextEdit::default(),
            render_devices: None,
            devices_request: Requests::default(),
            folder_request: Requests::default(),
            open_menu: None,
            app_picker_open: false,
        }
    }

    /// The saved capture mode, with the app chosen for this session.
    pub fn capture_mode(&self) -> CaptureMode {
        self.recorder.capture_mode(self.selected_app.clone())
    }

    pub fn render_device_id(&self) -> Option<String> {
        self.recorder.render_device_id()
    }

    /// A recording can start: an app capture needs its app, and a folder just
    /// chosen must be ready to take the WAV.
    pub fn can_record(&self) -> bool {
        self.preferences.is_some()
            && !self.folder_request.waiting()
            && !matches!(self.capture_mode(), CaptureMode::App { selected_app: None })
    }

    /// Starting, recording or saving the WAV.
    pub fn active(&self) -> bool {
        matches!(
            self.state,
            RecordingState::Preparing
                | RecordingState::Starting
                | RecordingState::Recording { .. }
                | RecordingState::Stopping
        )
    }

    /// The capture takes the microphone, or would with these settings.
    pub fn records_mic(&self) -> bool {
        self.preferences.as_ref().is_some_and(|preferences| {
            preferences
                .get()
                .mic_mode
                .effective_for(&self.capture_mode())
                != MicMode::Off
        })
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
