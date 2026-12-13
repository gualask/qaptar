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

/// How far a run has gone, which says what can be done with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStage {
    /// Its checkpoint cannot be read; when `recoverable`, the run can be made
    /// again in its place.
    Unreadable {
        recoverable: bool,
    },
    /// A chunk awaits its transcript, or its speakers are still to be found:
    /// it can be resumed.
    Unfinished,
    Finished,
}

/// The run on the screen.
pub struct SelectedRun {
    pub path: PathBuf,
    pub stage: RunStage,
    /// What it is made with, unless its checkpoint cannot be read.
    pub options: Option<TranscriptionOptions>,
}

/// What the transcription screen shows, and the service it drives.
pub struct TranscriptionScreen {
    pub asr: Arc<TranscriptionService>,
    /// Missing when the profile could not be loaded.
    pub preferences: Option<Arc<TranscriptionPreferences>>,
    /// Runs are kept in the profile folder: without one there are none.
    pub has_profile: bool,
    /// The key of the open menu of the toolbar.
    pub open_menu: Option<&'static str>,
    pub wav: Option<PathBuf>,
    /// The look for the run the WAV just chosen has.
    pub run_lookup: Requests,
    pub run: Option<SelectedRun>,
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
            open_menu: None,
            wav: None,
            run_lookup: Requests::default(),
            run: None,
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

    /// Nothing is under way: the WAV, its run and the options can change.
    pub fn ready(&self) -> bool {
        self.preferences.is_some() && !self.busy()
    }

    /// What a new run would be made with.
    pub fn options(&self) -> Option<TranscriptionOptions> {
        self.preferences
            .as_ref()
            .map(|preferences| preferences.get())
    }

    pub fn run_path(&self) -> Option<&PathBuf> {
        self.run.as_ref().map(|run| &run.path)
    }

    /// Where the selected run stands.
    pub fn run_stage(&self) -> Option<RunStage> {
        self.run.as_ref().map(|run| run.stage)
    }

    pub fn refresh_runs(&mut self) -> AppResult<()> {
        if self.has_profile {
            self.runs = self.asr.list_runs()?;
        }
        Ok(())
    }

    /// Lists the run of the job under way, whose checkpoint is written a
    /// little after the job starts.
    pub fn list_running_run(&mut self) -> AppResult<()> {
        let missing = self.run_path().is_some_and(|path| {
            !self
                .runs
                .iter()
                .any(|listed| Path::new(&listed.run_state_path) == path)
        });
        if missing {
            return self.refresh_runs();
        }
        Ok(())
    }

    /// Shows a run; a checkpoint that cannot be read leaves it selected, to be
    /// restarted.
    pub fn select_run(&mut self, path: PathBuf) -> AppResult<()> {
        let mut outcome = Ok(());
        self.clear_run();
        match self.asr.final_text(&path) {
            Ok(Some(found)) => {
                self.transcript = Some(found.text);
                outcome = found.not_rewritten.map_or(Ok(()), Err);
            }
            Ok(None) => {}
            Err(error) => outcome = Err(error),
        }
        match self.asr.load_run(&path) {
            Ok(run) => self.show_run(path, run),
            Err(error) => {
                self.wav = self.listed_wav(&path);
                self.run = Some(SelectedRun {
                    path,
                    stage: RunStage::Unreadable {
                        recoverable: checkpoint_is_recoverable(&error),
                    },
                    options: None,
                });
                outcome = Err(error);
            }
        }
        outcome
    }

    /// Shows the run at `path` with its WAV and its chunks.
    fn show_run(&mut self, path: PathBuf, run: TranscriptionRunState) {
        self.run = Some(SelectedRun {
            path,
            stage: if run.is_finished() {
                RunStage::Finished
            } else {
                RunStage::Unfinished
            },
            options: Some(run.base_options),
        });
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
        self.transcript = None;
        self.chunks.clear();
    }

    /// Shows a WAV, without any run it may have.
    pub fn show_wav(&mut self, path: PathBuf) {
        self.clear_run();
        self.wav = Some(path);
    }

    /// Shows the run of the job that has just started, made with `options`,
    /// unless the job is already over: its end says what to show.
    pub fn follow_job(&mut self, path: PathBuf, options: TranscriptionOptions) {
        if self.asr.is_busy() {
            self.clear_run();
            self.run = Some(SelectedRun {
                path,
                stage: RunStage::Unfinished,
                options: Some(options),
            });
        }
    }

    /// Follows a deletion: the selected run stays only if it still exists.
    pub fn refresh_after_removal(&mut self) -> AppResult<()> {
        let mut outcome = Ok(());
        if let Some(path) = self.run_path().cloned() {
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

    pub fn reset_preferences(&self) -> AppResult<()> {
        match &self.preferences {
            Some(preferences) => preferences.reset().map(|_| ()),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use qaptar_core::transcription::domain::{
        ChunkRunState, RUN_STATE_SCHEMA_VERSION, TranscriptionRunWavRef,
    };

    use super::*;

    fn screen() -> TranscriptionScreen {
        let (_, _, asr) = qaptar_core::wiring::build_app_services(None, None);
        TranscriptionScreen::new(asr, None, false)
    }

    /// A run with one chunk at `status`.
    fn run(status: ChunkStatus) -> TranscriptionRunState {
        TranscriptionRunState {
            schema_version: RUN_STATE_SCHEMA_VERSION,
            created_unix_ms: 0,
            wav: TranscriptionRunWavRef {
                path: "meeting.wav".into(),
                size_bytes: 0,
                modified_unix_ms: 0,
            },
            sample_rate_hz: 16_000,
            base_options: TranscriptionOptions::default(),
            chunks: vec![ChunkRunState {
                index: 0,
                start_sample: 0,
                len_samples: 16_000,
                status,
                options_used: TranscriptionOptions::default(),
                result: None,
                error: None,
            }],
            speakers: None,
        }
    }

    #[test]
    fn a_finished_run_is_finished_also_when_its_text_file_is_gone() {
        let mut screen = screen();

        screen.show_run("runs/meeting.json".into(), run(ChunkStatus::Done));

        assert_eq!(screen.transcript, None);
        assert_eq!(screen.run_stage(), Some(RunStage::Finished));
    }

    #[test]
    fn a_run_with_a_chunk_to_do_can_be_resumed() {
        for status in [ChunkStatus::Pending, ChunkStatus::Error] {
            let mut screen = screen();
            screen.show_run("runs/meeting.json".into(), run(status));
            assert_eq!(screen.run_stage(), Some(RunStage::Unfinished));
        }
    }
}
