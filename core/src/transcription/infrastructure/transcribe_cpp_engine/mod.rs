//! Runs the models with transcribe.cpp (ggml): Metal on Apple Silicon,
//! Vulkan on Windows when the build has it, the CPU otherwise. The model
//! stays loaded between chunks and jobs until another one is asked for.
//! The speech detector always computes on the CPU: it is too small to gain
//! from a GPU. The diarizer is loaded for each run that looks for
//! speakers, once its chunks are done, and freed after.

mod log_bridge;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use transcribe_cpp::{
    Backend, CancelToken, DiarizeOptions, DiarizeSession, DiarizeSessionOptions, Model,
    ModelOptions, RunOptions, Session, SessionOptions, SpeakerSegment, TimestampKind, VadOptions,
    VadSession, VadSessionOptions,
};

use crate::shared::kernel::error::{AppError, AppResult};
use crate::transcription::application::ports::{
    ENGINE_SAMPLE_RATE_HZ, EngineTranscript, ResolvedModel, TranscriptionEnginePort,
    TranscriptionEngineRequest,
};
use crate::transcription::domain::{SpeakerTurn, TimedWord, Transcript, TranscriptionOptions};

/// How often a running chunk checks whether the job was stopped.
const CANCEL_POLL: Duration = Duration::from_millis(20);

/// The audio the diarizer is given at a time, in samples: ten seconds. Fed
/// whole, an hour of audio takes it 1.7 GB of memory and three hours 4.6;
/// ten seconds at a time give the same turns in 0.9 GB for three hours,
/// about 0.7 of which is the audio itself (measured on macOS, 2026-12-10).
const DIARIZER_PIECE_SAMPLES: usize = 10 * ENGINE_SAMPLE_RATE_HZ as usize;

pub struct TranscribeCppEngine {
    model: Mutex<Slot<LoadedModel>>,
    detector: Mutex<Slot<VadSession>>,
}

struct LoadedModel {
    device: String,
    session: Session,
}

impl TranscribeCppEngine {
    pub fn new() -> Self {
        Self {
            model: Mutex::new(Slot::empty()),
            detector: Mutex::new(Slot::empty()),
        }
    }
}

impl Default for TranscribeCppEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// What stays loaded from one file, until another file is asked for.
struct Slot<T> {
    loaded: Option<(PathBuf, T)>,
}

impl<T> Slot<T> {
    fn empty() -> Self {
        Self { loaded: None }
    }

    /// What `path` loads, loading it with `load` in place of any other.
    fn get_or_load(
        &mut self,
        path: &Path,
        load: impl FnOnce(&Path) -> AppResult<T>,
    ) -> AppResult<&mut T> {
        if self.loaded.as_ref().is_some_and(|(of, _)| of == path) {
            return Ok(&mut self.loaded.as_mut().expect("checked above").1);
        }
        init_native()?;
        // Frees the previous one before loading the next.
        self.clear();
        let (_, loaded) = self.loaded.insert((path.to_path_buf(), load(path)?));
        Ok(loaded)
    }

    fn clear(&mut self) {
        self.loaded = None;
    }
}

/// The CPU threads the engine computes with: half of the CPUs, at most 4,
/// so that a transcription leaves the rest of the system responsive.
/// whisper.cpp caps its default at 4 too; transcribe.cpp's own default would
/// take every CPU up to 8.
fn cpu_threads() -> i32 {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    i32::try_from((cpus / 2).clamp(1, 4)).unwrap_or(1)
}

/// Routes the native logs and registers the compute backends, once per
/// process and before the first model loads; a build with runtime-loaded
/// backends finds them next to the executable.
fn init_native() -> AppResult<()> {
    static INIT: OnceLock<Result<(), String>> = OnceLock::new();
    INIT.get_or_init(|| {
        log_bridge::route_native_logs();
        transcribe_cpp::init_backends_default().map_err(|e| e.to_string())
    })
    .clone()
    .map_err(|message| AppError::infrastructure("init compute backends", message))
}

/// Loads a model file to compute on `backend`; `op` names the load in
/// errors.
fn load_native(path: &Path, backend: Backend, op: &'static str) -> AppResult<Model> {
    let options = ModelOptions {
        backend,
        ..ModelOptions::default()
    };
    Model::load_with(path, &options).map_err(|e| native(op, e))
}

/// Loads the model on the GPU when there is one, else on the CPU.
fn load_model(path: &Path) -> AppResult<LoadedModel> {
    let model = load_native(path, Backend::Auto, "load model")?;
    let session = model
        .session_with(&SessionOptions {
            n_threads: cpu_threads(),
            ..SessionOptions::default()
        })
        .map_err(|e| native("open session", e))?;
    Ok(LoadedModel {
        device: model.backend(),
        session,
    })
}

/// Loads the speech detector, always on the CPU.
fn load_detector(path: &Path) -> AppResult<VadSession> {
    let model = load_native(path, Backend::Cpu, "load speech detector")?;
    model
        .vad_session_with(&VadSessionOptions {
            n_threads: cpu_threads(),
        })
        .map_err(|e| native("open speech detector session", e))
}

/// Loads the diarizer on the GPU when there is one, else on the CPU.
fn load_diarizer(path: &Path) -> AppResult<DiarizeSession> {
    let model = load_native(path, Backend::Auto, "load diarizer")?;
    model
        .diarize_session_with(&DiarizeSessionOptions {
            n_threads: cpu_threads(),
        })
        .map_err(|e| native("open diarizer session", e))
}

impl TranscriptionEnginePort for TranscribeCppEngine {
    fn load(&self, model: &ResolvedModel) -> AppResult<String> {
        let mut slot = self.model.lock().unwrap();
        let loaded = slot.get_or_load(&model.files.model, load_model)?;
        Ok(loaded.device.clone())
    }

    /// Speech is any stretch Silero's own defaults call speech: half a
    /// chance or more, for at least a quarter of a second.
    fn has_speech(&self, model: &ResolvedModel, audio_16khz_mono_f32: &[f32]) -> AppResult<bool> {
        if audio_16khz_mono_f32.is_empty() {
            return Ok(false);
        }
        let mut slot = self.detector.lock().unwrap();
        let detector = slot.get_or_load(&model.files.speech_detector, load_detector)?;
        let heard = detector
            .run(audio_16khz_mono_f32, &VadOptions::default())
            .map_err(|e| native("detect speech", e))?;
        Ok(!heard.segments.is_empty())
    }

    fn transcribe(&self, req: TranscriptionEngineRequest<'_>) -> AppResult<EngineTranscript> {
        if req
            .should_cancel
            .is_some_and(|should_cancel| should_cancel())
        {
            return Err(AppError::cancelled("transcription cancelled"));
        }
        let mut slot = self.model.lock().unwrap();
        let loaded = slot.get_or_load(&req.model.files.model, load_model)?;
        let result = run_cancellable(
            &mut loaded.session,
            req.audio_16khz_mono_f32,
            &run_options(req.options),
            req.should_cancel,
        );
        if result.is_err() && loaded.session.was_aborted() {
            return Err(AppError::cancelled("transcription cancelled"));
        }
        engine_transcript(result)
    }

    /// With the diarizer's own offline preset, the one its authors give for
    /// files. Its turns are cut at a fixed 0.5 chance, with no shortest
    /// length; the service cleans them.
    fn find_speakers(
        &self,
        diarizer: &Path,
        audio_16khz_mono_f32: &[f32],
        should_cancel: &(dyn Fn() -> bool + Send + Sync),
    ) -> AppResult<Vec<SpeakerTurn>> {
        init_native()?;
        let mut session = load_diarizer(diarizer)?;
        let mut stream = session
            .stream(&DiarizeOptions::default())
            .map_err(|e| native("start diarizer", e))?;
        for piece in audio_16khz_mono_f32.chunks(DIARIZER_PIECE_SAMPLES) {
            if should_cancel() {
                return Err(AppError::cancelled("speaker search cancelled"));
            }
            stream.feed(piece).map_err(|e| native("find speakers", e))?;
        }
        let found = stream.flush().map_err(|e| native("find speakers", e))?;
        Ok(speaker_turns(&found.segments))
    }

    fn clear_model_cache(&self) {
        self.model.lock().unwrap().clear();
        self.detector.lock().unwrap().clear();
    }
}

/// The run in the options' language, timing each word for a run that
/// starts a line wherever the speaker changes.
fn run_options(options: &TranscriptionOptions) -> RunOptions {
    RunOptions {
        language: Some(options.language.clone()),
        timestamps: if options.speaker_lines {
            TimestampKind::Word
        } else {
            TimestampKind::None
        },
        ..RunOptions::default()
    }
}

/// Runs the session while a watcher stops it as soon as `should_cancel`
/// says so: a chunk can take seconds on the CPU.
fn run_cancellable(
    session: &mut Session,
    audio: &[f32],
    run: &RunOptions,
    should_cancel: Option<&(dyn Fn() -> bool + Send + Sync)>,
) -> transcribe_cpp::Result<transcribe_cpp::Transcript> {
    let Some(should_cancel) = should_cancel else {
        return session.run(audio, run);
    };
    let token = CancelToken::new();
    session.set_cancel_token(&token);
    let done = AtomicBool::new(false);
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                if should_cancel() {
                    token.cancel();
                    return;
                }
                std::thread::sleep(CANCEL_POLL);
            }
        });
        let result = session.run(audio, run);
        done.store(true, Ordering::Relaxed);
        result
    });
    session.clear_cancel_token();
    result
}

/// What the service gets of a run nobody stopped. A decode that reached the
/// most text the model writes for one call is not a failure: the error
/// carries what the model had written. A transcript that loops ends there
/// too: Cohere 2 has no stop of its own for one.
fn engine_transcript(
    result: transcribe_cpp::Result<transcribe_cpp::Transcript>,
) -> AppResult<EngineTranscript> {
    match result {
        Ok(whole) => Ok(EngineTranscript::Whole(transcript(&whole))),
        Err(transcribe_cpp::Error::OutputTruncated {
            partial: Some(written),
            ..
        }) => Ok(EngineTranscript::CutShort(transcript(&written))),
        Err(e) => Err(native("transcribe chunk", e)),
    }
}

/// The text and the words the model wrote, trimmed, without empty words.
fn transcript(native: &transcribe_cpp::Transcript) -> Transcript {
    Transcript {
        text: native.text.trim().to_string(),
        words: native
            .words
            .iter()
            .filter(|word| !word.text.trim().is_empty())
            .map(|word| TimedWord {
                start_ms: milliseconds(word.t0_ms),
                end_ms: milliseconds(word.t1_ms),
                text: word.text.trim().to_string(),
            })
            .collect(),
    }
}

/// The diarizer's turns in order of start, the turns of every speaker it
/// heard.
fn speaker_turns(segments: &[SpeakerSegment]) -> Vec<SpeakerTurn> {
    let mut turns: Vec<SpeakerTurn> = segments
        .iter()
        .filter_map(|segment| {
            Some(SpeakerTurn {
                start_ms: milliseconds(segment.t0_ms),
                end_ms: milliseconds(segment.t1_ms),
                speaker: u32::try_from(segment.speaker_id).ok()?,
            })
        })
        .collect();
    turns.sort_by_key(|turn| (turn.start_ms, turn.speaker));
    turns
}

fn milliseconds(native_ms: i64) -> u32 {
    u32::try_from(native_ms.max(0)).unwrap_or(u32::MAX)
}

fn native(op: &'static str, error: transcribe_cpp::Error) -> AppError {
    AppError::infrastructure(op, error.to_string())
}

#[cfg(test)]
mod tests {
    use transcribe_cpp::Error;

    use super::{engine_transcript, speaker_turns};
    use crate::shared::kernel::error::AppError;
    use crate::transcription::application::ports::EngineTranscript;
    use crate::transcription::domain::SpeakerTurn;

    fn written(text: &str) -> Option<Box<transcribe_cpp::Transcript>> {
        Some(Box::new(transcribe_cpp::Transcript {
            text: text.into(),
            ..Default::default()
        }))
    }

    #[test]
    fn a_decode_cut_short_gives_what_the_model_had_written() {
        let truncated = Error::OutputTruncated {
            message: "cap".into(),
            partial: written(" Parole dette, "),
        };

        let got = engine_transcript(Err(truncated)).unwrap();

        assert!(
            matches!(&got, EngineTranscript::CutShort(partial) if partial.text == "Parole dette,"),
            "{got:?}"
        );
    }

    #[test]
    fn any_other_failure_is_the_engine_s() {
        let no_text = Error::OutputTruncated {
            message: "cap".into(),
            partial: None,
        };

        for error in [Error::Backend("device lost".into()), no_text] {
            let got = engine_transcript(Err(error));

            assert!(
                matches!(got, Err(AppError::Infrastructure { .. })),
                "{got:?}"
            );
        }
    }

    #[test]
    fn a_transcript_keeps_its_words_with_their_times() {
        let native = transcribe_cpp::Transcript {
            text: " Sì, certo. ".into(),
            words: vec![
                transcribe_cpp::Word {
                    t0_ms: 120,
                    t1_ms: 300,
                    text: " Sì,".into(),
                    ..Default::default()
                },
                transcribe_cpp::Word {
                    t0_ms: 340,
                    t1_ms: 720,
                    text: "certo.".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let Ok(EngineTranscript::Whole(got)) = engine_transcript(Ok(native)) else {
            panic!("a whole transcript");
        };

        let words: Vec<_> = got
            .words
            .iter()
            .map(|word| (word.start_ms, word.end_ms, word.text.as_str()))
            .collect();
        assert_eq!(got.text, "Sì, certo.");
        assert_eq!(words, [(120, 300, "Sì,"), (340, 720, "certo.")]);
    }

    #[test]
    fn the_diarizer_s_turns_come_in_order_of_start() {
        let segment = |t0_ms, t1_ms, speaker_id| transcribe_cpp::SpeakerSegment {
            t0_ms,
            t1_ms,
            speaker_id,
            p: f32::NAN,
        };
        // Grouped by speaker, as the diarizer gives them.
        let segments = [
            segment(0, 900, 0),
            segment(4_000, 5_000, 0),
            segment(1_000, 3_000, 1),
        ];

        assert_eq!(
            speaker_turns(&segments),
            [
                SpeakerTurn {
                    start_ms: 0,
                    end_ms: 900,
                    speaker: 0
                },
                SpeakerTurn {
                    start_ms: 1_000,
                    end_ms: 3_000,
                    speaker: 1
                },
                SpeakerTurn {
                    start_ms: 4_000,
                    end_ms: 5_000,
                    speaker: 0
                },
            ]
        );
    }
}
