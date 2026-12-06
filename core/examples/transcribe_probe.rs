//! Transcription probe: runs one WAV through the real transcription service
//! (catalog, Hugging Face cache, chunking, merge, transcribe.cpp engine)
//! without launching the app, in a throwaway profile.
//!
//!   cargo run --release --example transcribe_probe -- meeting.wav out.txt
//!   MODEL=parakeet cargo run --release --example transcribe_probe -- meeting.wav out.txt
//!   CPU=1 LANGUAGE=en cargo run --release --example transcribe_probe -- meeting.wav out.txt
//!
//! Downloads the model when it is missing. Prints the device, the time and
//! any engine warning; writes the final text to the second argument.

use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use qaptar_core::transcription::application::types::{StartOutcome, TranscriptionState};
use qaptar_core::transcription::domain::{ComputeBackend, TranscriptionEvent, TranscriptionModel};
use qaptar_core::transcription::{StartTranscriptionRequest, TranscriptionDefaults};

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(wav), Some(out)) = (args.next(), args.next()) else {
        eprintln!("usage: transcribe_probe <wav> <out.txt>");
        std::process::exit(2);
    };
    let mut defaults = TranscriptionDefaults {
        model: match std::env::var("MODEL").as_deref() {
            Ok("parakeet") => TranscriptionModel::Parakeet,
            _ => TranscriptionModel::Cohere,
        },
        ..TranscriptionDefaults::default()
    };
    if std::env::var("CPU").is_ok_and(|v| v == "1") {
        defaults.backend = ComputeBackend::CpuOnly;
    }
    if let Ok(language) = std::env::var("LANGUAGE") {
        defaults.language = language;
    }
    println!(
        "model {:?}, language {}, backend {:?}",
        defaults.model, defaults.language, defaults.backend
    );

    let profile =
        std::env::temp_dir().join(format!("qaptar-transcribe-probe-{}", std::process::id()));
    std::fs::create_dir_all(&profile).unwrap();
    let (_, _, _, service) = qaptar_core::wiring::build_app_services(Some(&profile), None);

    let started = Instant::now();
    let (done_tx, done_rx) = mpsc::channel();
    let done_tx = Mutex::new(Some(done_tx));
    let warnings = Arc::new(Mutex::new(0u32));
    let seen = Arc::clone(&warnings);
    let downloaded = Arc::new(Mutex::new(0u8));
    let outcome = service.start(StartTranscriptionRequest {
        wav_path: PathBuf::from(&wav),
        defaults,
        on_started: None,
        on_progress: None,
        allow_model_download: true,
        on_model_download: Some(Arc::new(move |progress| {
            let mut last = downloaded.lock().unwrap();
            if progress.percent >= *last + 10 {
                *last = progress.percent;
                println!("download {}%", progress.percent);
            }
        })),
        on_event: Some(Arc::new(move |event| match &event {
            TranscriptionEvent::ModelReady { device, .. } => {
                println!(
                    "model ready on {device} after {:.1} s",
                    started.elapsed().as_secs_f32()
                );
            }
            TranscriptionEvent::EngineWarning(warning) => {
                *seen.lock().unwrap() += 1;
                println!("warning: {warning}");
            }
            TranscriptionEvent::ChunkFailed { .. } => println!("{event}"),
            _ => {}
        })),
        on_chunk: None,
        on_finished: Some(Arc::new(move |state, _| {
            if let Some(tx) = done_tx.lock().unwrap().take() {
                let _ = tx.send(state);
            }
        })),
    });
    match outcome {
        Ok(StartOutcome::Started { .. }) => {}
        other => panic!("not started: {other:?}"),
    }
    let state = done_rx.recv().unwrap();
    let elapsed = started.elapsed().as_secs_f32();
    match state {
        TranscriptionState::Completed { transcript, .. } => {
            std::fs::write(&out, &transcript.text).unwrap();
            println!(
                "done in {elapsed:.1} s, {} words, {} warnings → {out}",
                transcript.text.split_whitespace().count(),
                warnings.lock().unwrap()
            );
        }
        other => println!("ended as {other:?} after {elapsed:.1} s"),
    }
    let _ = std::fs::remove_dir_all(&profile);
}
