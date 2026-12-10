//! Transcribes a run's chunks one at a time, saving the run after each.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    ResolvedModel, TranscriptionEngineRequest, TranscriptionPorts,
};
use crate::transcription::application::types::{
    OnModelProgress, OnTranscriptionChunk, OnTranscriptionEvent, OnTranscriptionProgress,
};
use crate::transcription::domain::{
    CatalogItem, ChunkRunState, ChunkStatus, Transcript, TranscriptionEvent, TranscriptionOptions,
    TranscriptionRunState, catalog_file, chunk_number, final_text_if_complete, final_text_path,
    merge_chunks,
};

use super::TranscriptionService;
use super::chunk_outcome::transcribe_chunk;
use super::models::JobModel;

pub(super) struct ProcessUnfinishedChunksArgs<'a> {
    pub(super) audio: &'a [f32],
    pub(super) run_state: &'a mut TranscriptionRunState,
    pub(super) run_state_path: &'a Path,
    pub(super) base_options: &'a TranscriptionOptions,
    pub(super) ports: &'a TranscriptionPorts,
    pub(super) model: &'a JobModel,
    pub(super) on_model_download: Option<&'a OnModelProgress>,
    pub(super) on_progress: Option<&'a OnTranscriptionProgress>,
    pub(super) on_event: Option<&'a OnTranscriptionEvent>,
    pub(super) on_chunk: Option<&'a OnTranscriptionChunk>,
    pub(super) stop: &'a Arc<AtomicBool>,
    pub(super) stop_honored: &'a Arc<AtomicBool>,
}

/// Transcribes the chunks that await a transcript, failed ones included, in
/// order; stops at the first that fails.
pub(super) fn process_unfinished_chunks(
    mut args: ProcessUnfinishedChunksArgs<'_>,
) -> AppResult<Transcript> {
    let Some(model) = args.prepare_model()? else {
        // Stopped while downloading: the run stays as it was.
        args.stop_honored.store(true, Ordering::Relaxed);
        return Ok(merge_chunks(args.run_state));
    };

    let total_chunks = u32::try_from(args.run_state.chunks.len()).unwrap_or(u32::MAX);
    for i in 0..args.run_state.chunks.len() {
        if args.honor_stop() {
            break;
        }
        if !args.run_state.chunks[i].status.awaits_transcription() {
            continue;
        }
        if !args.transcribe_chunk_at(i, &model, total_chunks)? {
            args.stop_honored.store(true, Ordering::Relaxed);
            break;
        }
        args.ports
            .run_store
            .save(args.run_state_path, args.run_state)?;
        args.report_chunk(i);
        args.report_progress(total_chunks);
    }

    args.report_event(TranscriptionEvent::FinalizingTranscript);
    if let Some(text) = final_text_if_complete(args.run_state) {
        args.ports
            .run_store
            .write_final_text(&final_text_path(args.run_state_path), &text)?;
    }

    Ok(merge_chunks(args.run_state))
}

impl ProcessUnfinishedChunksArgs<'_> {
    /// Whether the job was asked to stop; if so, it says it is stopping.
    fn honor_stop(&self) -> bool {
        if !self.stop.load(Ordering::Relaxed) {
            return false;
        }
        self.stop_honored.store(true, Ordering::Relaxed);
        self.report_event(TranscriptionEvent::Cancelling);
        true
    }

    /// Finds the run's model and the speech detector, downloading them if
    /// allowed, and has the engine load the model; `None` when the job was
    /// stopped during the download.
    fn prepare_model(&self) -> AppResult<Option<ResolvedModel>> {
        self.report_event(TranscriptionEvent::ResolvingModel);
        let should_cancel = || self.stop.load(Ordering::Relaxed);
        let model = match self.model.library.resolve(
            self.base_options.model,
            self.model.allow_download,
            self.on_model_download,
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
        if let Some(cb) = self.on_chunk {
            cb(index, ChunkStatus::Error, String::new());
        }
        Err(error)
    }

    fn report_event(&self, event: TranscriptionEvent) {
        if let Some(cb) = self.on_event {
            cb(event);
        }
    }

    fn report_chunk(&self, i: usize) {
        let Some(cb) = self.on_chunk else {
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
        let Some(cb) = self.on_progress else {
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
