//! Transcribes a run's chunks one at a time, saving the run after each.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    ResolvedModel, TranscriptionEnginePort, TranscriptionEngineRequest, TranscriptionPorts,
    engine_audio_seconds,
};
use crate::transcription::application::types::{
    OnModelProgress, OnTranscriptionChunk, OnTranscriptionEvent, OnTranscriptionProgress,
};
use crate::transcription::domain::{
    CatalogItem, ChunkRunState, ChunkStatus, EngineWarning, Transcript, TranscriptionEvent,
    TranscriptionOptions, TranscriptionRunState, at_detector_level, catalog_file, chunk_number,
    filter_transcript, final_text_if_complete, final_text_path, merge_chunks,
};

use super::TranscriptionService;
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

/// What became of a chunk.
enum ChunkOutcome {
    /// The speech detector heard no speech in the chunk's `audio_s`: the
    /// model did not run.
    NoSpeech { audio_s: f32 },
    /// What the run keeps of the model's transcript, which may come with a
    /// warning.
    Transcribed(Transcript, Option<EngineWarning>),
}

impl ChunkOutcome {
    /// What the run keeps of the chunk, and what the job says about it, if
    /// anything.
    fn into_parts(self, number: u32, total: u32) -> (Transcript, Option<TranscriptionEvent>) {
        match self {
            Self::NoSpeech { audio_s } => {
                let nothing = Transcript {
                    text: String::new(),
                };
                let skipped = TranscriptionEvent::ChunkWithoutSpeech {
                    number,
                    total,
                    audio_s,
                };
                (nothing, Some(skipped))
            }
            Self::Transcribed(transcript, warning) => {
                (transcript, warning.map(TranscriptionEvent::EngineWarning))
            }
        }
    }
}

/// Transcribes a chunk in which the speech detector hears speech: on audio
/// without speech a model can write words nobody said. The detector hears
/// the chunk at its own level, the model as it was recorded. The run keeps
/// what `filter_transcript` leaves of the transcript.
fn transcribe_chunk(
    engine: &dyn TranscriptionEnginePort,
    req: TranscriptionEngineRequest<'_>,
) -> AppResult<ChunkOutcome> {
    let audio = req.audio_16khz_mono_f32;
    let audio_s = engine_audio_seconds(audio);
    if !engine.has_speech(req.model, &at_detector_level(audio))? {
        return Ok(ChunkOutcome::NoSpeech { audio_s });
    }
    let (transcript, warning) = filter_transcript(engine.transcribe(req)?, audio_s);
    Ok(ChunkOutcome::Transcribed(transcript, warning))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{ChunkOutcome, transcribe_chunk};
    use crate::shared::kernel::error::AppResult;
    use crate::transcription::application::ports::{
        ResolvedModel, TranscriptionEnginePort, TranscriptionEngineRequest,
    };
    use crate::transcription::domain::{Transcript, TranscriptionModel, TranscriptionOptions};

    /// An engine that answers every chunk with the same text, and hears
    /// speech in every chunk or in none.
    struct Answer {
        text: &'static str,
        speech: bool,
        calls: AtomicUsize,
    }

    impl TranscriptionEnginePort for Answer {
        fn load(&self, _model: &ResolvedModel) -> AppResult<String> {
            Ok("test".into())
        }

        fn has_speech(&self, _model: &ResolvedModel, _audio: &[f32]) -> AppResult<bool> {
            Ok(self.speech)
        }

        fn transcribe(&self, _req: TranscriptionEngineRequest<'_>) -> AppResult<Transcript> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            Ok(Transcript {
                text: self.text.into(),
            })
        }
    }

    /// An engine that hears speech in every chunk, and keeps the audio its
    /// detector and its model were given.
    #[derive(Default)]
    struct Recorder {
        heard: Mutex<Vec<f32>>,
        transcribed: Mutex<Vec<f32>>,
    }

    impl TranscriptionEnginePort for Recorder {
        fn load(&self, _model: &ResolvedModel) -> AppResult<String> {
            Ok("test".into())
        }

        fn has_speech(&self, _model: &ResolvedModel, audio: &[f32]) -> AppResult<bool> {
            *self.heard.lock().unwrap() = audio.to_vec();
            Ok(true)
        }

        fn transcribe(&self, req: TranscriptionEngineRequest<'_>) -> AppResult<Transcript> {
            *self.transcribed.lock().unwrap() = req.audio_16khz_mono_f32.to_vec();
            Ok(Transcript {
                text: "Parole.".into(),
            })
        }
    }

    fn transcribe(engine: &dyn TranscriptionEnginePort, audio: &[f32]) -> ChunkOutcome {
        let model = ResolvedModel {
            model: TranscriptionModel::Cohere,
            path: "model.gguf".into(),
            speech_detector: "detector.gguf".into(),
        };
        transcribe_chunk(
            engine,
            TranscriptionEngineRequest {
                audio_16khz_mono_f32: audio,
                model: &model,
                options: &TranscriptionOptions::default(),
                should_cancel: None,
            },
        )
        .unwrap()
    }

    /// The text kept and whether it came with a warning, or `None` for a
    /// chunk without speech; then the model's calls.
    fn run_chunk(
        text: &'static str,
        speech: bool,
        audio: &[f32],
    ) -> (Option<(String, bool)>, usize) {
        let engine = Answer {
            text,
            speech,
            calls: AtomicUsize::new(0),
        };
        let outcome = transcribe(&engine, audio);
        let kept = match outcome {
            ChunkOutcome::NoSpeech { .. } => None,
            ChunkOutcome::Transcribed(transcript, warning) => {
                Some((transcript.text, warning.is_some()))
            }
        };
        (kept, engine.calls.load(Ordering::Relaxed))
    }

    #[test]
    fn a_chunk_without_speech_never_reaches_the_model() {
        let long = [0.0; 3 * 16_000];

        assert_eq!(run_chunk("Parole mai dette.", false, &long), (None, 0));
    }

    #[test]
    fn the_detector_hears_a_weak_chunk_louder_and_the_model_as_recorded() {
        let weak: Vec<f32> = [0.001, -0.001].repeat(8_000);
        let engine = Recorder::default();

        transcribe(&engine, &weak);

        let heard = engine.heard.lock().unwrap();
        assert_eq!(heard.len(), weak.len());
        assert!(
            heard.iter().all(|sample| (sample.abs() - 0.1).abs() < 1e-4),
            "heard {:?}",
            &heard[..2]
        );
        assert_eq!(*engine.transcribed.lock().unwrap(), weak);
    }

    #[test]
    fn a_punctuation_only_transcript_is_dropped_without_a_warning() {
        let long = [0.5; 3 * 16_000];

        assert_eq!(
            run_chunk(" . ", true, &long),
            (Some((String::new(), false)), 1)
        );
        assert_eq!(
            run_chunk(" . ", true, &long[..16_000]),
            (Some((" . ".into(), false)), 1)
        );
    }

    #[test]
    fn an_empty_transcript_of_audio_with_speech_is_kept_with_a_warning() {
        let long = [0.5; 3 * 16_000];

        assert_eq!(run_chunk("", true, &long), (Some((String::new(), true)), 1));
    }
}
