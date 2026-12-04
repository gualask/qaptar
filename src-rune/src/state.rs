use std::{collections::BTreeMap, path::PathBuf};

use crate::{
    maintenance::Action,
    settings::{Draft, Preferences},
    transcription::{ChunkPreview, Progress, can_restart_run},
    tray::RecordingIcon,
};
use qaptar_core::transcription::TranscriptionDefaults;
use qaptar_core::{
    recording::{DiagnosticsService, RecordingService, RecordingState, WavToolsService},
    transcription::{
        TranscriptionService,
        infrastructure::run_store::{
            TranscriptionRunListItem, list_runs_in_dir, load_run_state, transcription_runs_dir,
        },
    },
};
use rune::{AppHandle, Tray};

use crate::recording::live::LiveRecording;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Workspace {
    #[default]
    Recording,
    Transcription,
}

pub struct State {
    pub window: Option<AppHandle<Self>>,
    pub settings: Option<Preferences>,
    pub profile_dir: Option<PathBuf>,
    pub recorder: RecordingService,
    pub wav_tools: WavToolsService,
    pub workspace: Workspace,
    pub pending_gains: Option<[f32; 2]>,
    pub settings_draft: Option<Draft>,
    pub show_settings: bool,
    pub session_transcription: Option<TranscriptionDefaults>,
    pub show_maintenance: bool,
    pub confirmation: Option<Action>,
    pub diagnostics: DiagnosticsService,
    pub tray: Option<Tray>,
    pub live_recording: LiveRecording,
    pub recording: RecordingState,
    pub asr: TranscriptionService,
    pub wav: Option<PathBuf>,
    pub last_recording: Option<PathBuf>,
    pub run: Option<PathBuf>,
    pub run_needs_recovery: bool,
    pub runs: Vec<TranscriptionRunListItem>,
    pub transcript: Option<String>,
    pub chunks: BTreeMap<u32, ChunkPreview>,
    pub show_chunks: bool,
    pub show_logs: bool,
    pub transcribing: bool,
    pub cancelling: bool,
    pub progress: Option<Progress>,
    pub message: Option<String>,
}

impl State {
    pub fn load() -> Self {
        let profile_dir = std::env::var_os("QAPTAR_PROFILE_DIR")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| dirs::config_dir().map(|dir| dir.join("com.andrea.qaptar")));
        let (settings, message) = match &profile_dir {
            Some(dir) => match qaptar_core::wiring::build_preferences(dir) {
                Ok((recording, transcription)) => (
                    Some(Preferences {
                        recording,
                        transcription,
                    }),
                    None,
                ),
                Err(error) => (None, Some(error.to_string())),
            },
            None => (
                None,
                Some("Cartella di configurazione non disponibile.".into()),
            ),
        };
        let (recorder, _, diagnostics, wav_tools, asr) = qaptar_core::wiring::build_app_services();
        if let Some(settings) = &settings {
            let (render, mic) = settings.recording.gains_db();
            recorder.set_gains_db(render, mic);
        }
        if let Some(dir) = &profile_dir {
            let output = settings
                .as_ref()
                .and_then(|settings| settings.recording.output_dir());
            qaptar_core::shared::kernel::diagnostic::crash_log::init_crash_logging(
                dir.clone(),
                output,
            );
        }

        let mut state = Self {
            window: None,
            settings,
            profile_dir,
            recorder,
            wav_tools,
            workspace: Workspace::default(),
            pending_gains: None,
            settings_draft: None,
            show_settings: false,
            session_transcription: None,
            show_maintenance: false,
            confirmation: None,
            diagnostics,
            tray: None,
            live_recording: LiveRecording::default(),
            recording: RecordingState::Idle,
            asr,
            wav: None,
            last_recording: None,
            run: None,
            run_needs_recovery: false,
            runs: Vec::new(),
            transcript: None,
            chunks: BTreeMap::new(),
            show_chunks: false,
            show_logs: false,
            transcribing: false,
            cancelling: false,
            progress: None,
            message,
        };
        if state.settings.is_some() {
            state.refresh_runs();
        }
        state
    }

    pub fn sync_recording(&mut self) {
        let previous_icon = RecordingIcon::from(&self.recording);
        self.recording = self.recorder.state();
        if let Some(tray) = &self.tray {
            let icon = RecordingIcon::from(&self.recording);
            if icon != previous_icon
                && let Err(error) = tray.set_icon(icon.image())
            {
                eprintln!("Qaptar tray: {error}");
            }
            let text = match self.recording {
                RecordingState::Idle => "Qaptar · Pronto",
                RecordingState::Starting { .. } => "Qaptar · Avvio registrazione",
                RecordingState::Recording { .. } => "Qaptar · Registrazione in corso",
                RecordingState::Stopping { .. } => "Qaptar · Salvataggio WAV",
                RecordingState::Error { .. } => "Qaptar · Errore di registrazione",
            };
            tray.set_tooltip(text);
        }
    }

    pub fn recording_active(&self) -> bool {
        matches!(
            self.recording,
            RecordingState::Starting { .. }
                | RecordingState::Recording { .. }
                | RecordingState::Stopping { .. }
        )
    }

    pub fn refresh_runs(&mut self) {
        if let Some(dir) = &self.profile_dir {
            match list_runs_in_dir(&transcription_runs_dir(dir), 50) {
                Ok(response) => self.runs = response.items,
                Err(error) => self.message = Some(error.to_string()),
            }
        }
    }

    pub fn select_run(&mut self, path: PathBuf) {
        self.message = None;
        self.run_needs_recovery = false;
        let final_text = path.with_extension("final.txt");
        self.transcript = match std::fs::read_to_string(final_text) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                self.message = Some(error.to_string());
                None
            }
        };
        match load_run_state(&path) {
            Ok(run) => {
                self.wav = Some(PathBuf::from(run.wav.path));
                self.chunks = run
                    .chunks
                    .into_iter()
                    .map(|chunk| {
                        let preview = ChunkPreview {
                            status: chunk.status,
                            text: chunk.result.map(|result| result.text).unwrap_or_default(),
                            error: chunk.error,
                        };
                        (chunk.index, preview)
                    })
                    .collect();
            }
            Err(error) => {
                self.chunks.clear();
                self.run_needs_recovery = can_restart_run(&error);
                self.wav = self.runs.iter().find_map(|run| {
                    (std::path::Path::new(&run.run_state_path) == path)
                        .then(|| PathBuf::from(&run.wav_path))
                });
                self.message = Some(error.to_string());
            }
        }
        self.run = Some(path);
    }

    pub fn select_wav(&mut self, path: PathBuf) {
        self.message = None;
        self.transcript = None;
        self.chunks.clear();
        self.run = None;
        self.run_needs_recovery = false;
        if let Some(dir) = &self.profile_dir {
            match qaptar_core::transcription::infrastructure::run_store::compute_run_state_path(
                dir, &path,
            ) {
                Ok(run) if run.is_file() => self.select_run(run),
                Ok(_) => {}
                Err(error) => self.message = Some(error.to_string()),
            }
        }
        self.wav = Some(path);
    }

    pub fn report<E: std::fmt::Display>(&mut self, result: Result<(), E>) {
        self.message = result.err().map(|error| error.to_string());
    }
}
