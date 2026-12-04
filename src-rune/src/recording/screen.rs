use std::{path::PathBuf, sync::Arc};

use qaptar_core::{
    recording::{
        DiagnosticsService, RecordingPreferences, RecordingService, RecordingState, WavToolsService,
    },
    shared::kernel::error::AppResult,
};

use super::live::LiveRecording;

/// What the recording screen shows, and the services it drives.
pub struct RecordingScreen {
    pub recorder: RecordingService,
    pub diagnostics: DiagnosticsService,
    pub wav_tools: WavToolsService,
    /// Missing when the profile could not be loaded: nothing can be recorded.
    pub preferences: Option<Arc<RecordingPreferences>>,
    pub state: RecordingState,
    pub live: LiveRecording,
    /// Gains being dragged: applied live, saved when the slider is released.
    pub pending_gains: Option<[f32; 2]>,
    pub last_recording: Option<PathBuf>,
}

impl RecordingScreen {
    pub fn new(
        recorder: RecordingService,
        diagnostics: DiagnosticsService,
        wav_tools: WavToolsService,
        preferences: Option<Arc<RecordingPreferences>>,
    ) -> Self {
        Self {
            recorder,
            diagnostics,
            wav_tools,
            preferences,
            state: RecordingState::Idle,
            live: LiveRecording::default(),
            pending_gains: None,
            last_recording: None,
        }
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
