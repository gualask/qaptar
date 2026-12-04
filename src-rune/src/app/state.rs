use std::path::{Path, PathBuf};

use qaptar_core::{recording::domain::CaptureMode, shared::kernel::diagnostic::crash_log};
use rune::{AppHandle, Tray, Tx};

use crate::{
    recording::{
        self, RecordingHost, RecordingScreen,
        tray_icon::{self, RecordingIcon},
    },
    transcription::{self, TranscriptionHost, TranscriptionScreen},
    ui::{Confirmation, UiHost, errors::UserText},
};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Workspace {
    #[default]
    Recording,
    Transcription,
}

pub struct State {
    pub window: Option<AppHandle<Self>>,
    pub tray: Option<Tray>,
    /// The icon the tray shows.
    tray_icon: RecordingIcon,
    pub workspace: Workspace,
    pub show_settings: bool,
    pub show_maintenance: bool,
    pub show_logs: bool,
    pub confirmation: Option<Confirmation<Self>>,
    pub message: Option<String>,
    pub recording: RecordingScreen,
    pub transcription: TranscriptionScreen,
}

impl State {
    pub fn load() -> Self {
        let profile_dir = std::env::var_os("QAPTAR_PROFILE_DIR")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| dirs::config_dir().map(|dir| dir.join("com.andrea.qaptar")));
        let (preferences, mut message) = match &profile_dir {
            Some(dir) => match qaptar_core::wiring::build_preferences(dir) {
                Ok(preferences) => (Some(preferences), None),
                Err(error) => (None, Some(error.user_text())),
            },
            None => (
                None,
                Some("Cartella di configurazione non disponibile.".into()),
            ),
        };
        let (recorder, system, diagnostics, wav_tools, asr) =
            qaptar_core::wiring::build_app_services(profile_dir.as_deref(), preferences.as_ref());
        if let Some(dir) = &profile_dir {
            let output = preferences
                .as_ref()
                .and_then(|preferences| preferences.recording.output_dir());
            crash_log::init_crash_logging(dir.clone(), output);
        }
        let (recording_preferences, transcription_preferences) = match preferences {
            Some(preferences) => (Some(preferences.recording), Some(preferences.transcription)),
            None => (None, None),
        };
        let loaded = transcription_preferences.is_some();
        let mut transcription =
            TranscriptionScreen::new(asr, transcription_preferences, profile_dir.is_some());
        if loaded && let Err(error) = transcription.refresh_runs() {
            message = Some(error.user_text());
        }
        let mut state = Self {
            window: None,
            tray: None,
            tray_icon: RecordingIcon::Idle,
            workspace: Workspace::default(),
            show_settings: false,
            show_maintenance: false,
            show_logs: false,
            confirmation: None,
            message,
            recording: RecordingScreen::new(
                recorder,
                system,
                diagnostics,
                wav_tools,
                recording_preferences,
            ),
            transcription,
        };
        recording::handlers::refresh_render_devices(&mut state);
        if matches!(state.recording.capture_mode(), CaptureMode::App { .. }) {
            recording::handlers::refresh_apps(&mut state);
        }
        state
    }

    /// Both modules' preferences were loaded.
    pub fn has_preferences(&self) -> bool {
        self.recording.preferences.is_some() && self.transcription.preferences.is_some()
    }

    pub fn show_workspace(&mut self, workspace: Workspace) {
        self.workspace = workspace;
        self.show_settings = false;
        self.show_maintenance = false;
        self.confirmation = None;
    }
}

impl UiHost for State {
    fn handle(&self) -> Option<AppHandle<Self>> {
        self.window.clone()
    }

    fn message_mut(&mut self) -> &mut Option<String> {
        &mut self.message
    }

    fn confirmation_mut(&mut self) -> &mut Option<Confirmation<Self>> {
        &mut self.confirmation
    }

    fn busy(&self) -> bool {
        self.recording.active() || self.transcription.transcribing()
    }
}

impl RecordingHost for State {
    fn recording(&self) -> &RecordingScreen {
        &self.recording
    }

    fn recording_mut(&mut self) -> &mut RecordingScreen {
        &mut self.recording
    }

    fn recording_changed(&mut self) {
        let Some(tray) = &self.tray else {
            return;
        };
        let icon = RecordingIcon::from(&self.recording.state);
        if icon != self.tray_icon {
            match tray.set_icon(icon.image()) {
                Ok(()) => self.tray_icon = icon,
                Err(error) => eprintln!("Qaptar tray: {error}"),
            }
        }
        tray.set_tooltip(tray_icon::tooltip(&self.recording.state));
    }

    fn recording_saved(&mut self, wav: &Path) {
        if !self.transcription.transcribing() {
            transcription::handlers::select_wav(self, wav.to_path_buf());
        }
    }

    fn can_transcribe(&self) -> bool {
        !self.transcription.transcribing() && self.transcription.preferences.is_some()
    }

    fn transcribe(&mut self, wav: PathBuf, tx: &mut Tx) {
        self.show_workspace(Workspace::Transcription);
        if self.transcription.wav.as_ref() != Some(&wav) {
            transcription::handlers::select_wav(self, wav);
        }
        if self.transcription.run.is_none() {
            transcription::handlers::start(self, tx);
        }
    }
}

impl TranscriptionHost for State {
    fn transcription(&self) -> &TranscriptionScreen {
        &self.transcription
    }

    fn transcription_mut(&mut self) -> &mut TranscriptionScreen {
        &mut self.transcription
    }

    fn last_recording(&self) -> Option<&Path> {
        self.recording.last_recording.as_deref()
    }

    fn show_settings(&mut self) {
        self.show_settings = true;
        self.show_maintenance = false;
        self.confirmation = None;
        self.message = None;
    }

    fn settings_shown(&self) -> bool {
        self.show_settings
    }
}
