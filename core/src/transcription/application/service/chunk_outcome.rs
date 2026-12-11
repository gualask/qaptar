//! What becomes of one chunk: left without a text for want of speech, or
//! transcribed, in two halves when the engine cuts it short.

use crate::shared::kernel::error::AppResult;
use crate::transcription::application::ports::{
    ENGINE_SAMPLE_RATE_HZ, EngineTranscript, TranscriptionEnginePort, TranscriptionEngineRequest,
    engine_audio_seconds,
};
use crate::transcription::domain::{
    EngineWarning, Transcript, TranscriptionEvent, at_detector_level, filter_transcript,
    halving_point, join_texts, ms_at_sample, without_loop,
};

/// What became of a chunk.
pub(super) enum ChunkOutcome {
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
    pub(super) fn into_parts(
        self,
        number: u32,
        total: u32,
    ) -> (Transcript, Option<TranscriptionEvent>) {
        match self {
            Self::NoSpeech { audio_s } => {
                let nothing = Transcript::default();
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
pub(super) fn transcribe_chunk(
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
/// what the engine had written of that half before any loop. The second
/// half's words are timed from the chunk's start, as the first half's.
fn transcribe_halves(
    engine: &dyn TranscriptionEnginePort,
    req: TranscriptionEngineRequest<'_>,
) -> AppResult<(Transcript, bool)> {
    let audio = req.audio_16khz_mono_f32;
    let cut = halving_point(audio, ENGINE_SAMPLE_RATE_HZ);
    let (first, second) = audio.split_at(cut);
    let second_starts_ms = ms_at_sample(cut as u64, ENGINE_SAMPLE_RATE_HZ);
    let mut texts = Vec::new();
    let mut words = Vec::new();
    let mut partial = false;
    for (half, starts_ms) in [(first, 0), (second, second_starts_ms)] {
        let half = TranscriptionEngineRequest {
            audio_16khz_mono_f32: half,
            ..req
        };
        let Some((kept, cut_short)) = transcribe_half(engine, half)? else {
            continue;
        };
        partial |= cut_short;
        words.extend(kept.words.into_iter().map(|word| word.later_by(starts_ms)));
        texts.push(kept.text);
    }
    let text = join_texts(&req.options.language, texts.iter().map(String::as_str));
    Ok((Transcript { text, words }, partial))
}

/// A half's transcript, and whether the engine cut it short: then it keeps
/// what the engine had written before any loop. `None` without speech.
fn transcribe_half(
    engine: &dyn TranscriptionEnginePort,
    req: TranscriptionEngineRequest<'_>,
) -> AppResult<Option<(Transcript, bool)>> {
    Ok(
        transcribe_speech(engine, req)?.map(|transcribed| match transcribed {
            EngineTranscript::Whole(transcript) => (transcript, false),
            EngineTranscript::CutShort(written) => (without_loop(written), true),
        }),
    )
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
    use std::path::Path;

    use crate::transcription::domain::{
        EngineWarning, RunFiles, SpeakerTurn, TimedWord, Transcript, TranscriptionModel,
        TranscriptionOptions,
    };

    /// What every engine of these tests answers when asked for speakers.
    fn no_speakers() -> AppResult<Vec<SpeakerTurn>> {
        unreachable!("a chunk never looks for speakers")
    }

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
            Ok(EngineTranscript::Whole(Transcript::from(self.text)))
        }

        fn find_speakers(
            &self,
            _diarizer: &Path,
            _audio: &[f32],
            _should_cancel: &(dyn Fn() -> bool + Send + Sync),
        ) -> AppResult<Vec<SpeakerTurn>> {
            no_speakers()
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
            Ok(EngineTranscript::Whole(Transcript::from("Parole.")))
        }

        fn find_speakers(
            &self,
            _diarizer: &Path,
            _audio: &[f32],
            _should_cancel: &(dyn Fn() -> bool + Send + Sync),
        ) -> AppResult<Vec<SpeakerTurn>> {
            no_speakers()
        }
    }

    /// An engine that writes a word for each second of audio, `max_words`
    /// at most, timed from the start of its audio: past them it is cut
    /// short. Its detector hears speech in anything but silence.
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
                words: (0..count as u32)
                    .map(|i| TimedWord {
                        start_ms: i * 1000,
                        end_ms: i * 1000 + 500,
                        text: "sì".into(),
                    })
                    .collect(),
            };
            Ok(if seconds > self.max_words {
                EngineTranscript::CutShort(words(self.max_words))
            } else {
                EngineTranscript::Whole(words(seconds))
            })
        }

        fn find_speakers(
            &self,
            _diarizer: &Path,
            _audio: &[f32],
            _should_cancel: &(dyn Fn() -> bool + Send + Sync),
        ) -> AppResult<Vec<SpeakerTurn>> {
            no_speakers()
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
            Ok(EngineTranscript::CutShort(Transcript::from(format!(
                "Parole dette{}",
                " e un".repeat(60)
            ))))
        }

        fn find_speakers(
            &self,
            _diarizer: &Path,
            _audio: &[f32],
            _should_cancel: &(dyn Fn() -> bool + Send + Sync),
        ) -> AppResult<Vec<SpeakerTurn>> {
            no_speakers()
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
            files: RunFiles {
                model: "model.gguf".into(),
                speech_detector: "detector.gguf".into(),
                diarizer: None,
            },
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

    /// The halves are cut in the pause at 15 s: the second half's first
    /// word, at its start, is at 15 s in the chunk.
    #[test]
    fn the_second_half_s_words_are_timed_from_the_chunk_s_start() {
        let engine = Limited::of(20);
        let ChunkOutcome::Transcribed(transcript, _) = transcribe(&engine, &thirty_seconds(true))
        else {
            panic!("the chunk has speech");
        };

        let starts: Vec<u32> = transcript.words.iter().map(|word| word.start_ms).collect();
        assert_eq!(starts.len(), 30);
        assert_eq!(
            (starts[14], starts[15], starts[29]),
            (14_000, 15_000, 29_000)
        );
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
