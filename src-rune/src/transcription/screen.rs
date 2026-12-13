use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use qaptar_core::{
    shared::kernel::error::AppResult,
    transcription::{
        ModelJob, ModelProgress, ModelStatus, TranscriptionPreferences, TranscriptionProgress,
        TranscriptionService,
        domain::{
            ChunkStatus, TranscriptionOptions, TranscriptionRunListItem, TranscriptionRunState,
            checkpoint_is_recoverable,
        },
    },
};

use super::settings::Draft;
use crate::ui::background::Requests;

pub struct ChunkPreview {
    pub status: ChunkStatus,
    pub text: String,
}

pub enum Progress {
    Preparing,
    Download(ModelProgress),
    /// A folder being checked for the model's files.
    Scan(ModelProgress),
    Chunks(TranscriptionProgress),
}

/// What the transcription screen shows, and the service it drives.
pub struct TranscriptionScreen {
    pub asr: Arc<TranscriptionService>,
    /// Missing when the profile could not be loaded.
    pub preferences: Option<Arc<TranscriptionPreferences>>,
    /// Runs are kept in the profile folder: without one there are none.
    pub has_profile: bool,
    /// Options for this session's new runs, in place of the saved ones.
    pub session_defaults: Option<TranscriptionOptions>,
    /// The settings being edited.
    pub draft: Option<Draft>,
    pub wav: Option<PathBuf>,
    /// The look for the run the WAV just chosen has.
    pub run_lookup: Requests,
    pub run: Option<PathBuf>,
    /// The selected run's checkpoint cannot be read; it can be restarted.
    pub run_needs_recovery: bool,
    /// The selected run is not finished: a chunk awaits its transcript, or
    /// its speakers are still to be found. It can be resumed.
    pub run_resumable: bool,
    pub runs: Vec<TranscriptionRunListItem>,
    pub transcript: Option<String>,
    pub chunks: BTreeMap<u32, ChunkPreview>,
    pub show_chunks: bool,
    pub progress: Option<Progress>,
    /// A transcription was asked for; the service still checks its files.
    pub job_request: Requests,
    /// The model's variants and whether each is on the computer.
    pub models: Vec<ModelStatus>,
    pub models_request: Requests,
    /// The download or folder search running instead of a transcription.
    pub model_job: Option<ModelJob>,
}

impl TranscriptionScreen {
    pub fn new(
        asr: TranscriptionService,
        preferences: Option<Arc<TranscriptionPreferences>>,
        has_profile: bool,
    ) -> Self {
        Self {
            asr: Arc::new(asr),
            preferences,
            has_profile,
            session_defaults: None,
            draft: None,
            wav: None,
            run_lookup: Requests::default(),
            run: None,
            run_needs_recovery: false,
            run_resumable: false,
            runs: Vec::new(),
            transcript: None,
            chunks: BTreeMap::new(),
            show_chunks: false,
            progress: None,
            job_request: Requests::default(),
            models: Vec::new(),
            models_request: Requests::default(),
            model_job: None,
        }
    }

    /// A transcription job is starting, running or finishing.
    pub fn transcribing(&self) -> bool {
        self.busy() && self.model_job.is_none()
    }

    /// A transcription, a model download or a folder search is under way.
    pub fn busy(&self) -> bool {
        self.asr.is_busy() || self.job_request.waiting()
    }

    /// The service runs a job the user has not asked to stop yet.
    pub fn cancellable(&self) -> bool {
        self.asr.is_busy() && !self.cancelling()
    }

    /// The user asked the running transcription to stop and it has not yet.
    pub fn cancelling(&self) -> bool {
        self.asr.is_cancelling()
    }

    /// The options of a new run: this session's, or the saved ones.
    pub fn defaults(&self) -> Option<TranscriptionOptions> {
        self.session_defaults.clone().or_else(|| {
            self.preferences
                .as_ref()
                .map(|preferences| preferences.get())
        })
    }

    pub fn refresh_runs(&mut self) -> AppResult<()> {
        if self.has_profile {
            self.runs = self.asr.list_runs()?;
        }
        Ok(())
    }

    /// Shows a run; a checkpoint that cannot be read leaves it selected, to be
    /// restarted.
    pub fn select_run(&mut self, path: PathBuf) -> AppResult<()> {
        let mut outcome = Ok(());
        self.clear_run();
        self.transcript = match self.asr.final_text(&path) {
            Ok(text) => text,
            Err(error) => {
                outcome = Err(error);
                None
            }
        };
        match self.asr.load_run(&path) {
            Ok(run) => self.show_run(run),
            Err(error) => {
                self.run_needs_recovery = checkpoint_is_recoverable(&error);
                self.wav = self.listed_wav(&path);
                outcome = Err(error);
            }
        }
        self.run = Some(path);
        outcome
    }

    /// Shows the run's WAV and chunks, and whether it can be resumed.
    fn show_run(&mut self, run: TranscriptionRunState) {
        self.run_resumable = !run.is_finished();
        self.wav = Some(PathBuf::from(run.wav.path));
        self.chunks = run
            .chunks
            .into_iter()
            .map(|chunk| {
                let preview = ChunkPreview {
                    status: chunk.status,
                    text: chunk.result.map(|result| result.text).unwrap_or_default(),
                };
                (chunk.index, preview)
            })
            .collect();
    }

    /// The WAV of the run at `path`, as the list of runs gives it.
    fn listed_wav(&self, path: &Path) -> Option<PathBuf> {
        self.runs.iter().find_map(|run| {
            (Path::new(&run.run_state_path) == path).then(|| PathBuf::from(&run.wav_path))
        })
    }

    /// Forgets the selected run and what was shown of it, with any look for
    /// another.
    pub fn clear_run(&mut self) {
        self.run_lookup.forget();
        self.run = None;
        self.run_needs_recovery = false;
        self.run_resumable = false;
        self.transcript = None;
        self.chunks.clear();
    }

    /// Shows a WAV, without any run it may have.
    pub fn show_wav(&mut self, path: PathBuf) {
        self.clear_run();
        self.wav = Some(path);
    }

    /// Shows the run of the job that has just started. `false` when the job
    /// is already over: its end says what to show.
    pub fn follow_job(&mut self, run: PathBuf) -> bool {
        let running = self.asr.is_busy();
        if running {
            self.clear_run();
            self.run = Some(run);
        }
        running
    }

    /// Follows a deletion: the selected run stays only if it still exists.
    pub fn refresh_after_removal(&mut self) -> AppResult<()> {
        let mut outcome = Ok(());
        if let Some(path) = self.run.clone() {
            if self.asr.run_exists(&path) {
                outcome = self.select_run(path);
            } else {
                self.clear_run();
                self.show_chunks = false;
            }
        }
        let refreshed = self.refresh_runs();
        outcome.and(refreshed)
    }

    pub fn reset_preferences(&mut self) -> AppResult<()> {
        self.session_defaults = None;
        match &self.preferences {
            Some(preferences) => preferences.reset().map(|_| ()),
            None => Ok(()),
        }
    }
}
