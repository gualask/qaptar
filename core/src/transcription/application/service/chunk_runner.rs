//! Transcribes a run's chunks one at a time, saving the run after each.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    ResolvedModel, TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionPorts,
};
use crate::transcription::application::types::{
    OnModelProgress, OnTranscriptionChunk, OnTranscriptionEvent, OnTranscriptionProgress,
};
use crate::transcription::domain::{
    ChunkStatus, EngineWarning, Transcript, TranscriptionEvent, TranscriptionOptions,
    TranscriptionRunState, catalog_model, final_text_if_complete, merge_chunks,
};

use super::TranscriptionService;
use super::job_runner::SAMPLE_RATE_HZ;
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

    let final_txt_path = args.run_state_path.with_extension("final.txt");
    if let Some(cb) = args.on_event {
        cb(TranscriptionEvent::FinalizingTranscript);
    }
    if let Some(text) = final_text_if_complete(args.run_state) {
        args.ports
            .run_store
            .write_final_text(&final_txt_path, &text)?;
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
        if let Some(cb) = self.on_event {
            cb(TranscriptionEvent::Cancelling);
        }
        true
    }

    /// Finds the run's model, downloading it if allowed, and has the engine
    /// load it; `None` when the job was stopped during the download.
    fn prepare_model(&self) -> AppResult<Option<ResolvedModel>> {
        if let Some(cb) = self.on_event {
            cb(TranscriptionEvent::ResolvingModel);
        }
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

        let device = self.ports.engine.load(&model, self.base_options)?;
        if let Some(cb) = self.on_event {
            let entry = catalog_model(model.model);
            cb(TranscriptionEvent::ModelReady {
                repo_id: entry.repo_id.to_string(),
                revision: entry.commit.to_string(),
                device,
            });
        }
        Ok(Some(model))
    }

    /// Transcribes chunk `i` into the run state; `false` when the job was
    /// stopped meanwhile. A failure is recorded on the chunk, saved and
    /// reported, then returned.
    fn transcribe_chunk_at(
        &mut self,
        i: usize,
        model: &ResolvedModel,
        total_chunks: u32,
    ) -> AppResult<bool> {
        let chunk = &self.run_state.chunks[i];
        let start = usize::try_from(chunk.start_sample).unwrap_or(0);
        let end = start
            .saturating_add(chunk.len_samples as usize)
            .min(self.audio.len());
        if let Some(cb) = self.on_event {
            cb(TranscriptionEvent::TranscribingChunk {
                number: (i as u32).saturating_add(1),
                total: total_chunks,
            });
        }

        let stop = self.stop;
        let should_cancel = || stop.load(Ordering::Relaxed);
        let transcribed = transcribe_chunk(
            self.ports.engine.as_ref(),
            TranscriptionEngineRequest {
                audio_16khz_mono_f32: &self.audio[start..end],
                model,
                options: self.base_options,
                should_cancel: Some(&should_cancel),
            },
        );

        let chunk = &mut self.run_state.chunks[i];
        chunk.options_used = self.base_options.clone();
        match transcribed {
            Ok((transcript, warning)) => {
                if let (Some(cb), Some(warning)) = (self.on_event, warning) {
                    cb(TranscriptionEvent::EngineWarning(warning));
                }
                chunk.status = ChunkStatus::Done;
                chunk.result = Some(transcript.into());
                chunk.error = None;
                Ok(true)
            }
            Err(AppError::Cancelled { .. }) => Ok(false),
            Err(e) => self.record_failure(i, total_chunks, e),
        }
    }

    fn record_failure(&mut self, i: usize, total_chunks: u32, error: AppError) -> AppResult<bool> {
        let chunk = &mut self.run_state.chunks[i];
        chunk.status = ChunkStatus::Error;
        let msg = error.to_string();
        if let Some(cb) = self.on_event {
            cb(TranscriptionEvent::ChunkFailed {
                number: (i as u32).saturating_add(1),
                total: total_chunks,
                error: msg.clone(),
            });
        }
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

/// Transcribes a chunk, keeping only what the run's filters let through:
/// a chunk too quiet to hold speech never reaches the model, and a transcript
/// of punctuation alone is dropped. Whatever is kept may come with a warning.
fn transcribe_chunk(
    engine: &dyn TranscriptionEnginePort,
    req: TranscriptionEngineRequest<'_>,
) -> AppResult<(Transcript, Option<EngineWarning>)> {
    let options = req.options;
    let audio = req.audio_16khz_mono_f32;
    let empty = || Transcript {
        text: String::new(),
        segments: options.model.has_word_timestamps().then_some(Vec::new()),
    };
    if options.filters.skips(audio) {
        return Ok((empty(), None));
    }
    let transcript = engine.transcribe(req)?;
    let audio_s = audio.len() as f32 / SAMPLE_RATE_HZ as f32;
    if options.filters.drops(&transcript.text, audio_s) {
        return Ok((empty(), None));
    }
    let warning = EngineWarning::for_transcript(&transcript.text, audio_s);
    Ok((transcript, warning))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::transcribe_chunk;
    use crate::shared::kernel::error::AppResult;
    use crate::transcription::application::ports::{
        ResolvedModel, TranscriptionEnginePort, TranscriptionEngineRequest,
    };
    use crate::transcription::domain::{Transcript, TranscriptionModel, TranscriptionOptions};

    /// An engine that answers every chunk with the same text.
    struct Answer {
        text: &'static str,
        calls: AtomicUsize,
    }

    impl TranscriptionEnginePort for Answer {
        fn load(
            &self,
            _model: &ResolvedModel,
            _options: &TranscriptionOptions,
        ) -> AppResult<String> {
            Ok("test".into())
        }

        fn transcribe(&self, _req: TranscriptionEngineRequest<'_>) -> AppResult<Transcript> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            Ok(Transcript {
                text: self.text.into(),
                segments: None,
            })
        }
    }

    /// The text kept, whether it came with a warning, and the engine's calls.
    fn run_chunk(
        text: &'static str,
        options: &TranscriptionOptions,
        audio: &[f32],
    ) -> (String, bool, usize) {
        let engine = Answer {
            text,
            calls: AtomicUsize::new(0),
        };
        let model = ResolvedModel {
            model: TranscriptionModel::Parakeet,
            path: "model.gguf".into(),
        };
        let (transcript, warning) = transcribe_chunk(
            &engine,
            TranscriptionEngineRequest {
                audio_16khz_mono_f32: audio,
                model: &model,
                options,
                should_cancel: None,
            },
        )
        .unwrap();
        (
            transcript.text,
            warning.is_some(),
            engine.calls.load(Ordering::Relaxed),
        )
    }

    fn opts() -> TranscriptionOptions {
        TranscriptionOptions {
            model: TranscriptionModel::Parakeet,
            ..TranscriptionOptions::default()
        }
    }

    #[test]
    fn a_quiet_chunk_never_reaches_the_model() {
        let mut options = opts();
        options.filters.skip_low_level.enabled = true;

        assert_eq!(
            run_chunk("Sì.", &options, &[0.0; 16_000]),
            (String::new(), false, 0)
        );
        assert_eq!(
            run_chunk("Sì.", &options, &[0.5; 16_000]),
            ("Sì.".into(), false, 1)
        );
    }

    #[test]
    fn a_punctuation_only_transcript_is_dropped_without_a_warning() {
        let options = opts();
        let long = [0.5; 3 * 16_000];

        assert_eq!(run_chunk(" . ", &options, &long), (String::new(), false, 1));
        assert_eq!(
            run_chunk(" . ", &options, &long[..16_000]),
            (" . ".into(), false, 1)
        );
    }

    #[test]
    fn an_empty_transcript_of_long_audio_is_kept_with_a_warning() {
        let long = [0.5; 3 * 16_000];

        assert_eq!(run_chunk("", &opts(), &long), (String::new(), true, 1));
    }
}
