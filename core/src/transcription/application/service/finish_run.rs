//! Does what a run has left, saving the run after each step: its chunks one
//! at a time, then, for a run with `speaker_lines`, who speaks when; then
//! writes the final text of a run that is done.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    ResolvedModel, TranscriptionEngineRequest, TranscriptionPorts,
};
use crate::transcription::application::types::TranscriptionCallbacks;
use crate::transcription::domain::{
    CatalogItem, ChunkRunState, ChunkStatus, RunStep, SpeakerTurn, Speakers, Transcript,
    TranscriptionEvent, TranscriptionOptions, TranscriptionRunState, catalog_file, chunk_number,
    final_text_if_complete, final_text_path, merge_chunks,
};

use super::TranscriptionService;
use super::chunk_outcome::transcribe_chunk;
use super::models::JobModel;

pub(super) struct FinishRunArgs<'a> {
    pub(super) audio: &'a [f32],
    pub(super) run_state: &'a mut TranscriptionRunState,
    pub(super) run_state_path: &'a Path,
    pub(super) base_options: &'a TranscriptionOptions,
    /// The WAV has another run at `run_state_path`, which this one takes the
    /// place of once it is ready to transcribe.
    pub(super) replaces_run: bool,
    pub(super) ports: &'a TranscriptionPorts,
    pub(super) model: &'a JobModel,
    pub(super) callbacks: &'a TranscriptionCallbacks,
    pub(super) stop: &'a Arc<AtomicBool>,
    pub(super) stop_honored: &'a Arc<AtomicBool>,
}

/// Transcribes the chunks that await a transcript, failed ones included, in
/// order, and stops at the first that fails; then finds the speakers when
/// that is the run's next step. Writes the final text once the run is done.
pub(super) fn finish_run(mut args: FinishRunArgs<'_>) -> AppResult<Transcript> {
    let Some(model) = args.prepare_model()?.filter(|_| !args.honor_stop()) else {
        // Stopped before the first chunk: what the WAV has stays as it was.
        args.stop_honored.store(true, Ordering::Relaxed);
        return Ok(merge_chunks(args.run_state));
    };
    if args.replaces_run {
        args.replace_old_run()?;
    }

    args.transcribe_chunks(&model)?;
    if !args.find_speakers(&model)? {
        args.stop_honored.store(true, Ordering::Relaxed);
        return Ok(merge_chunks(args.run_state));
    }

    args.report_event(TranscriptionEvent::FinalizingTranscript);
    if let Some(text) = final_text_if_complete(args.run_state) {
        args.ports
            .run_store
            .write_final_text(&final_text_path(args.run_state_path), &text)?;
    }

    Ok(merge_chunks(args.run_state))
}

impl FinishRunArgs<'_> {
    /// Whether the job was asked to stop; if so, it says it is stopping.
    fn honor_stop(&self) -> bool {
        if !self.stop.load(Ordering::Relaxed) {
            return false;
        }
        self.stop_honored.store(true, Ordering::Relaxed);
        self.report_event(TranscriptionEvent::Cancelling);
        true
    }

    /// Finds the run's files, downloading them if allowed, and has the
    /// engine load the model; `None` when the job was stopped during the
    /// download.
    fn prepare_model(&self) -> AppResult<Option<ResolvedModel>> {
        self.report_event(TranscriptionEvent::ResolvingModel);
        let should_cancel = || self.stop.load(Ordering::Relaxed);
        let model = match self.model.library.resolve(
            self.base_options,
            self.model.allow_download,
            self.callbacks.on_model_download.as_ref(),
            &should_cancel,
        ) {
            Err(AppError::Cancelled { .. }) => return Ok(None),
            resolved => resolved?,
        };

        let device = self.ports.engine.load(&model)?;
        let entry = catalog_file(CatalogItem::Model(model.model));
        self.report_event(TranscriptionEvent::ModelReady {
            repo_id: entry.repo_id.to_string(),
            revision: entry.commit.to_string(),
            device,
        });
        Ok(Some(model))
    }

    /// Archives the run the WAV has and writes this one in its place.
    fn replace_old_run(&self) -> AppResult<()> {
        let dir = self.ports.run_store.archive(self.run_state_path)?;
        self.report_event(TranscriptionEvent::OldRunArchived { dir });
        self.ports
            .run_store
            .save(self.run_state_path, self.run_state)
    }

    /// Transcribes the chunks that await a transcript, saving the run after
    /// each, until one fails or the job is stopped.
    fn transcribe_chunks(&mut self, model: &ResolvedModel) -> AppResult<()> {
        let total_chunks = u32::try_from(self.run_state.chunks.len()).unwrap_or(u32::MAX);
        for i in 0..self.run_state.chunks.len() {
            if self.honor_stop() {
                break;
            }
            if !self.run_state.chunks[i].status.awaits_transcription() {
                continue;
            }
            if !self.transcribe_chunk_at(i, model, total_chunks)? {
                self.stop_honored.store(true, Ordering::Relaxed);
                break;
            }
            self.ports
                .run_store
                .save(self.run_state_path, self.run_state)?;
            self.report_chunk(i);
            self.report_progress(total_chunks);
        }
        Ok(())
    }

    /// Transcribes chunk `i` into the run state, or leaves it without a
    /// text when it holds no speech; `false` when the job was stopped
    /// meanwhile. A failure is recorded on the chunk, saved and reported,
    /// then returned.
    fn transcribe_chunk_at(
        &mut self,
        i: usize,
        model: &ResolvedModel,
        total_chunks: u32,
    ) -> AppResult<bool> {
        let number = chunk_number(i as u32);
        self.report_event(TranscriptionEvent::TranscribingChunk {
            number,
            total: total_chunks,
        });

        let stop = self.stop;
        let should_cancel = || stop.load(Ordering::Relaxed);
        let transcribed = transcribe_chunk(
            self.ports.engine.as_ref(),
            TranscriptionEngineRequest {
                audio_16khz_mono_f32: chunk_audio(self.audio, &self.run_state.chunks[i]),
                model,
                options: self.base_options,
                should_cancel: Some(&should_cancel),
            },
        );
        self.run_state.chunks[i].options_used = self.base_options.clone();
        let outcome = match transcribed {
            Ok(outcome) => outcome,
            Err(AppError::Cancelled { .. }) => return Ok(false),
            Err(e) => return self.record_failure(i, total_chunks, e),
        };

        let (transcript, event) = outcome.into_parts(number, total_chunks);
        if let Some(event) = event {
            self.report_event(event);
        }
        let chunk = &mut self.run_state.chunks[i];
        chunk.status = ChunkStatus::Done;
        chunk.result = Some(transcript.into());
        chunk.error = None;
        Ok(true)
    }

    /// Finds who speaks when, for a run whose next step it is, and saves
    /// them with the run. A diarizer that fails is saved too, with a
    /// warning: the run is finished, its text one paragraph. `false` when
    /// the job was stopped before or meanwhile: the run still awaits its
    /// speakers.
    fn find_speakers(&mut self, model: &ResolvedModel) -> AppResult<bool> {
        let Some(diarizer) = &model.files.diarizer else {
            return Ok(true);
        };
        if self.run_state.next_step() != Some(RunStep::Speakers) {
            return Ok(true);
        }
        if self.stop_honored.load(Ordering::Relaxed) || self.honor_stop() {
            return Ok(false);
        }
        self.report_event(TranscriptionEvent::FindingSpeakers);
        let stop = self.stop;
        let should_cancel = || stop.load(Ordering::Relaxed);
        let found = match self
            .ports
            .engine
            .find_speakers(diarizer, self.audio, &should_cancel)
        {
            Ok(turns) => self.found(turns),
            Err(AppError::Cancelled { .. }) => return Ok(false),
            Err(error) => self.not_found(&error),
        };
        self.run_state.speakers = Some(found);
        self.ports
            .run_store
            .save(self.run_state_path, self.run_state)?;
        Ok(true)
    }

    /// The speakers the diarizer found, reported with how many they are.
    fn found(&self, turns: Vec<SpeakerTurn>) -> Speakers {
        let mut speakers: Vec<u32> = turns.iter().map(|turn| turn.speaker).collect();
        speakers.sort_unstable();
        speakers.dedup();
        self.report_event(TranscriptionEvent::SpeakersFound {
            speakers: u32::try_from(speakers.len()).unwrap_or(u32::MAX),
            turns: u32::try_from(turns.len()).unwrap_or(u32::MAX),
        });
        Speakers::Found(turns)
    }

    /// The diarizer's failure, reported as a warning.
    fn not_found(&self, error: &AppError) -> Speakers {
        let error = error.to_string();
        self.report_event(TranscriptionEvent::SpeakersNotFound {
            error: error.clone(),
        });
        Speakers::Failed(error)
    }

    fn record_failure(&mut self, i: usize, total_chunks: u32, error: AppError) -> AppResult<bool> {
        let msg = error.to_string();
        self.report_event(TranscriptionEvent::ChunkFailed {
            number: chunk_number(i as u32),
            total: total_chunks,
            error: msg.clone(),
        });
        let chunk = &mut self.run_state.chunks[i];
        chunk.status = ChunkStatus::Error;
        chunk.error = Some(msg);
        chunk.result = None;
        let index = chunk.index;
        self.ports
            .run_store
            .save(self.run_state_path, self.run_state)?;
        if let Some(cb) = &self.callbacks.on_chunk {
            cb(index, ChunkStatus::Error, String::new());
        }
        Err(error)
    }

    fn report_event(&self, event: TranscriptionEvent) {
        if let Some(cb) = &self.callbacks.on_event {
            cb(event);
        }
    }

    fn report_chunk(&self, i: usize) {
        let Some(cb) = &self.callbacks.on_chunk else {
            return;
        };
        let chunk = &self.run_state.chunks[i];
        let text = chunk
            .result
            .as_ref()
            .map(|r| r.text.clone())
            .unwrap_or_default();
        cb(chunk.index, chunk.status, text);
    }

    fn report_progress(&self, total_chunks: u32) {
        let Some(cb) = &self.callbacks.on_progress else {
            return;
        };
        let done_chunks = self
            .run_state
            .chunks
            .iter()
            .filter(|c| c.status == ChunkStatus::Done)
            .count() as u32;
        cb(TranscriptionService::progress_for(
            done_chunks,
            total_chunks,
        ));
    }
}

/// The chunk's samples in the run's audio.
fn chunk_audio<'a>(audio: &'a [f32], chunk: &ChunkRunState) -> &'a [f32] {
    let start = usize::try_from(chunk.start_sample).unwrap_or(0);
    let end = start
        .saturating_add(chunk.len_samples as usize)
        .min(audio.len());
    &audio[start..end]
}
