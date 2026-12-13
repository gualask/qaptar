//! Transcription probe: runs one WAV through the real transcription service
//! (catalog, Hugging Face cache, chunking, merge, transcribe.cpp engine)
//! without launching the app, in a throwaway profile.
//!
//!   cargo run --release --example transcribe_probe -- meeting.wav out.txt
//!   MODEL=nano cargo run --release --example transcribe_probe -- meeting.wav out.txt
//!   LANGUAGE=en cargo run --release --example transcribe_probe -- meeting.wav out.txt
//!   CHUNKS=1 cargo run --release --example transcribe_probe -- meeting.wav out.txt
//!   SPEAKER_LINES=1 cargo run --release --example transcribe_probe -- meeting.wav out.txt
//!
//! Downloads the model and the speech detector when they are missing, and
//! the diarizer with `SPEAKER_LINES=1`. Prints the device, the time, the
//! chunks skipped for want of speech, the speakers found and any engine
//! warning, and with `CHUNKS=1` each chunk's text, to tell a transcription
//! error from a join error; writes the final text to the second argument.

use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use qaptar_core::transcription::application::types::{StartOutcome, TranscriptionState};
use qaptar_core::transcription::domain::{
    TranscriptionEvent, TranscriptionModel, TranscriptionOptions,
};
use qaptar_core::transcription::{
    OnTranscriptionChunk, StartTranscriptionRequest, TranscriptionCallbacks, TranscriptionService,
};

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(wav), Some(out)) = (args.next(), args.next()) else {
        eprintln!("usage: transcribe_probe <wav> <out.txt>");
        std::process::exit(2);
    };
    let options = options_from_env();
    println!(
        "model {:?}, language {}, speaker lines {}",
        options.model, options.language, options.speaker_lines
    );

    let profile = ThrowawayProfile::create();
    let (_, _, service) = qaptar_core::wiring::build_app_services(Some(&profile.0), None);

    let started = Instant::now();
    let (state, warnings) = transcribe(&service, &wav, options, started);
    let elapsed = started.elapsed().as_secs_f32();
    match state {
        TranscriptionState::Completed { transcript, .. } => {
            std::fs::write(&out, &transcript.text).unwrap();
            println!(
                "done in {elapsed:.1} s, {} words, {warnings} warnings → {out}",
                transcript.text.split_whitespace().count(),
            );
        }
        other => println!("ended as {other:?} after {elapsed:.1} s"),
    }
}

/// The model and the language the environment asks for.
fn options_from_env() -> TranscriptionOptions {
    let mut options = TranscriptionOptions {
        model: match std::env::var("MODEL").as_deref() {
            Ok("nano") => TranscriptionModel::CohereNano,
            _ => TranscriptionModel::Cohere,
        },
        speaker_lines: std::env::var("SPEAKER_LINES").is_ok_and(|v| v == "1"),
        ..TranscriptionOptions::default()
    };
    if let Ok(language) = std::env::var("LANGUAGE") {
        options.language = language;
    }
    options
}

/// The probe's profile folder, removed when the probe ends, however it ends.
struct ThrowawayProfile(PathBuf);

impl ThrowawayProfile {
    fn create() -> Self {
        let dir =
            std::env::temp_dir().join(format!("qaptar-transcribe-probe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for ThrowawayProfile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs the WAV through the service, printing what the job reports, and
/// waits for its end: the state it ended in, and the engine's warnings.
fn transcribe(
    service: &TranscriptionService,
    wav: &str,
    options: TranscriptionOptions,
    started: Instant,
) -> (TranscriptionState, u32) {
    let (done_tx, done_rx) = mpsc::channel();
    let done_tx = Mutex::new(Some(done_tx));
    let warnings = Arc::new(Mutex::new(0u32));
    let seen = Arc::clone(&warnings);
    let downloaded = Mutex::new(0u8);
    let outcome = service.start(StartTranscriptionRequest {
        wav_path: PathBuf::from(wav),
        options,
        allow_model_download: true,
        callbacks: TranscriptionCallbacks {
            on_progress: None,
            on_model_download: Some(Arc::new(move |progress| {
                let mut last = downloaded.lock().unwrap();
                if progress.percent >= *last + 10 {
                    *last = progress.percent;
                    println!("download {}%", progress.percent);
                }
            })),
            on_event: Some(Arc::new(move |event| print_event(&event, started, &seen))),
            on_chunk: std::env::var("CHUNKS").is_ok_and(|v| v == "1").then(
                || -> OnTranscriptionChunk {
                    Arc::new(|index, status, text| println!("chunk {index} {status:?}: {text}"))
                },
            ),
            on_finished: Some(Arc::new(move |state, _| {
                if let Some(tx) = done_tx.lock().unwrap().take() {
                    let _ = tx.send(state);
                }
            })),
        },
    });
    match outcome {
        Ok(StartOutcome::Started { .. }) => {}
        other => panic!("not started: {other:?}"),
    }
    let state = done_rx.recv().unwrap();
    let warnings = *warnings.lock().unwrap();
    (state, warnings)
}

/// Prints the events the probe is about: where the model computes, the
/// chunks skipped or failed, the speakers, and the engine's warnings, which
/// it counts.
fn print_event(event: &TranscriptionEvent, started: Instant, warnings: &Mutex<u32>) {
    match event {
        TranscriptionEvent::ModelReady { device, .. } => {
            println!(
                "model ready on {device} after {:.1} s",
                started.elapsed().as_secs_f32()
            );
        }
        TranscriptionEvent::EngineWarning(warning) => {
            *warnings.lock().unwrap() += 1;
            println!("warning: {warning}");
        }
        TranscriptionEvent::ChunkWithoutSpeech { .. }
        | TranscriptionEvent::ChunkFailed { .. }
        | TranscriptionEvent::SpeakersNotFound { .. } => println!("{event}"),
        TranscriptionEvent::FindingSpeakers | TranscriptionEvent::SpeakersFound { .. } => {
            println!("{event} after {:.1} s", started.elapsed().as_secs_f32())
        }
        _ => {}
    }
}
