//! Transcribes a run's chunks one at a time, saving the run after each.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    ENGINE_SAMPLE_RATE_HZ, EngineTranscript, ResolvedModel, TranscriptionEnginePort,
    TranscriptionEngineRequest, TranscriptionPorts, engine_audio_seconds,
};
use crate::transcription::application::types::{
    OnModelProgress, OnTranscriptionChunk, OnTranscriptionEvent, OnTranscriptionProgress,
};
use crate::transcription::domain::{
    CatalogItem, ChunkRunState, ChunkStatus, EngineWarning, Transcript, TranscriptionEvent,
    TranscriptionOptions, TranscriptionRunState, at_detector_level, catalog_file, chunk_number,
    filter_transcript, final_text_if_complete, final_text_path, halving_point, join_texts,
    merge_chunks, without_loop,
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

/// Transcribes a chunk in which the speech detector hears speech, in two
/// halves when the engine cuts it short as a whole. The run keeps what
/// `filter_transcript` leaves of the transcript, with a warning when it is
/// partial: the engine cut a half short too.
fn transcribe_chunk(
    engine: &dyn TranscriptionEnginePort,
    req: TranscriptionEngineRequest<'_>,
) -> AppResult<ChunkOutcome> {
    let audio_s = engine_audio_seconds(req.audio_16khz_mono_f32);
    let (transcript, partial) = match transcribe_speech(engine, req)? {
        None => return Ok(ChunkOutcome::NoSpeech { audio_s }),
        Some(EngineTranscript::Whole(transcript)) => (transcript, false),
        Some(EngineTranscript::CutShort(_)) => transcribe_halves(engine, req)?,
    };
    let (transcript, suspicious) = filter_transcript(transcript, audio_s);
    let warning = if partial {
        Some(EngineWarning::PartialTranscript {
            details: format!("cut short, {audio_s:.1} s of audio"),
        })
    } else {
        suspicious
    };
    Ok(ChunkOutcome::Transcribed(transcript, warning))
}

/// What the model writes for the request's audio, or `None` when the speech
/// detector hears no speech in it: on audio without speech a model can
/// write words nobody said. The detector hears the audio at its own level,
/// the model as it was recorded.
fn transcribe_speech(
    engine: &dyn TranscriptionEnginePort,
    req: TranscriptionEngineRequest<'_>,
) -> AppResult<Option<EngineTranscript>> {
    if !engine.has_speech(req.model, &at_detector_level(req.audio_16khz_mono_f32))? {
        return Ok(None);
    }
    engine.transcribe(req).map(Some)
}

/// Transcribes the two halves of a chunk the engine cut short as a whole:
/// each half has for itself all the text the engine writes for a chunk.
/// Says whether the engine cut a half short too; the transcript then keeps
/// what the engine had written of that half before any loop.
fn transcribe_halves(
    engine: &dyn TranscriptionEnginePort,
    req: TranscriptionEngineRequest<'_>,
) -> AppResult<(Transcript, bool)> {
    let audio = req.audio_16khz_mono_f32;
    let (first, second) = audio.split_at(halving_point(audio, ENGINE_SAMPLE_RATE_HZ));
    let mut texts = Vec::new();
    let mut partial = false;
    for half in [first, second] {
        let half = TranscriptionEngineRequest {
            audio_16khz_mono_f32: half,
            ..req
        };
        match transcribe_speech(engine, half)? {
            None => {}
            Some(EngineTranscript::Whole(transcript)) => texts.push(transcript.text),
            Some(EngineTranscript::CutShort(written)) => {
                partial = true;
                texts.push(without_loop(written).text);
            }
        }
    }
    let text = join_texts(&req.options.language, texts.iter().map(String::as_str));
    Ok((Transcript { text }, partial))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{ChunkOutcome, transcribe_chunk};
    use crate::shared::kernel::error::AppResult;
    use crate::transcription::application::ports::{
        EngineTranscript, ResolvedModel, TranscriptionEnginePort, TranscriptionEngineRequest,
    };
    use crate::transcription::domain::{
        EngineWarning, Transcript, TranscriptionModel, TranscriptionOptions,
    };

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

        fn transcribe(&self, _req: TranscriptionEngineRequest<'_>) -> AppResult<EngineTranscript> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            Ok(EngineTranscript::Whole(Transcript {
                text: self.text.into(),
            }))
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

        fn transcribe(&self, req: TranscriptionEngineRequest<'_>) -> AppResult<EngineTranscript> {
            *self.transcribed.lock().unwrap() = req.audio_16khz_mono_f32.to_vec();
            Ok(EngineTranscript::Whole(Transcript {
                text: "Parole.".into(),
            }))
        }
    }

    /// An engine that writes a word for each second of audio, `max_words`
    /// at most: past them it is cut short. Its detector hears speech in
    /// anything but silence.
    struct Limited {
        max_words: usize,
        calls: AtomicUsize,
    }

    impl Limited {
        fn of(max_words: usize) -> Self {
            Self {
                max_words,
                calls: AtomicUsize::new(0),
            }
        }
    }

    impl TranscriptionEnginePort for Limited {
        fn load(&self, _model: &ResolvedModel) -> AppResult<String> {
            Ok("test".into())
        }

        fn has_speech(&self, _model: &ResolvedModel, audio: &[f32]) -> AppResult<bool> {
            Ok(audio.iter().any(|&sample| sample != 0.0))
        }

        fn transcribe(&self, req: TranscriptionEngineRequest<'_>) -> AppResult<EngineTranscript> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            let seconds = req.audio_16khz_mono_f32.len() / 16_000;
            let words = |count: usize| Transcript {
                text: vec!["sì"; count].join(" "),
            };
            Ok(if seconds > self.max_words {
                EngineTranscript::CutShort(words(self.max_words))
            } else {
                EngineTranscript::Whole(words(seconds))
            })
        }
    }

    /// An engine cut short on anything, after two words and a loop.
    struct Looping;

    impl TranscriptionEnginePort for Looping {
        fn load(&self, _model: &ResolvedModel) -> AppResult<String> {
            Ok("test".into())
        }

        fn has_speech(&self, _model: &ResolvedModel, _audio: &[f32]) -> AppResult<bool> {
            Ok(true)
        }

        fn transcribe(&self, _req: TranscriptionEngineRequest<'_>) -> AppResult<EngineTranscript> {
            Ok(EngineTranscript::CutShort(Transcript {
                text: format!("Parole dette{}", " e un".repeat(60)),
            }))
        }
    }

    /// Thirty seconds of sound, the second half when `second_half` says so,
    /// with a pause of a tenth of a second at the middle.
    fn thirty_seconds(second_half: bool) -> Vec<f32> {
        let mut audio = vec![0.5; 30 * 16_000];
        let middle = 15 * 16_000;
        let pause_end = if second_half {
            middle + 1_600
        } else {
            audio.len()
        };
        audio[middle..pause_end].fill(0.0);
        audio
    }

    /// The words kept, the warning, and the model's calls.
    fn run_limited(max_words: usize, audio: &[f32]) -> (usize, Option<EngineWarning>, usize) {
        let engine = Limited::of(max_words);
        let ChunkOutcome::Transcribed(transcript, warning) = transcribe(&engine, audio) else {
            panic!("the chunk has speech");
        };
        let words = transcript.text.split_whitespace().count();
        (words, warning, engine.calls.load(Ordering::Relaxed))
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
    fn a_chunk_cut_short_is_transcribed_in_two_halves() {
        assert_eq!(run_limited(20, &thirty_seconds(true)), (30, None, 3));
    }

    #[test]
    fn a_half_cut_short_too_keeps_what_was_written_with_a_warning() {
        let (words, warning, calls) = run_limited(10, &thirty_seconds(true));

        assert_eq!((words, calls), (20, 3));
        assert!(
            matches!(warning, Some(EngineWarning::PartialTranscript { .. })),
            "{warning:?}"
        );
    }

    #[test]
    fn a_half_cut_short_in_a_loop_keeps_the_first_copy_of_the_loop() {
        let ChunkOutcome::Transcribed(transcript, warning) =
            transcribe(&Looping, &thirty_seconds(true))
        else {
            panic!("the chunk has speech");
        };

        assert_eq!(transcript.text, "Parole dette e un Parole dette e un");
        assert!(
            matches!(warning, Some(EngineWarning::PartialTranscript { .. })),
            "{warning:?}"
        );
    }

    #[test]
    fn a_half_without_speech_never_reaches_the_model() {
        assert_eq!(run_limited(20, &thirty_seconds(false)), (15, None, 2));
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
