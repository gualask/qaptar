//! The actions on the chosen job: start it, stop it, make it again, and take
//! its text.

use std::path::PathBuf;
use std::sync::Arc;

use qaptar_core::shared::kernel::error::{AppError, AppResult};
use qaptar_core::transcription::{
    ResumeTranscriptionRequest, StartOutcome, StartTranscriptionRequest, TranscriptionService,
    domain::final_text_path,
};
use rune::{FileDialogOptions, Tx};

use super::{Progress, TranscriptionHost, job_events, messages, model_handlers};
use crate::ui::Confirmation;

pub fn start<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    start_with(state, false);
}

fn start_with<S: TranscriptionHost>(state: &mut S, allow_model_download: bool) {
    let Some(request) = start_request(state, allow_model_download) else {
        return;
    };
    let options = request.options.clone();
    request_job(
        state,
        move |asr| asr.start(request),
        |state, started| match started {
            Ok(StartOutcome::Started { run_state_path }) => {
                state
                    .transcription_mut()
                    .follow_job(run_state_path, options);
            }
            Ok(StartOutcome::Existing { run_state_path }) => {
                let screen = state.transcription_mut();
                let refreshed = screen.refresh_runs();
                let selected = screen.select_run(run_state_path);
                state.report(selected.and(refreshed));
            }
            Err(error) => refused(state, error, |state, _| start_with(state, true)),
        },
    );
}

/// Asks the service for a transcription. The service checks the WAV and the
/// model's files before it answers: the screen is busy meanwhile.
fn request_job<S: TranscriptionHost, T: Send + 'static>(
    state: &mut S,
    ask: impl FnOnce(&TranscriptionService) -> AppResult<T> + Send + 'static,
    answered: impl FnOnce(&mut S, AppResult<T>) + Send + 'static,
) {
    *state.message_mut() = None;
    let screen = state.transcription_mut();
    screen.run_lookup.forget();
    screen.progress = Some(Progress::Preparing);
    let asr = Arc::clone(&screen.asr);
    state.background_last(
        |state| &mut state.transcription_mut().job_request,
        move || ask(&asr),
        |state, answer, _| {
            let screen = state.transcription_mut();
            if !screen.busy() {
                screen.progress = None;
            }
            answered(state, answer);
        },
    );
}

/// Reports why a job did not start. A missing model asks first whether to
/// download it: then `retry` starts the job again, allowed to.
fn refused<S: TranscriptionHost>(
    state: &mut S,
    error: AppError,
    retry: impl FnOnce(&mut S, &mut Tx) + 'static,
) {
    if !model_handlers::ask_for_missing(state, &error, retry) {
        state.fail(error);
    }
}

/// A new run for the selected WAV, with the options chosen now.
fn start_request<S: TranscriptionHost>(
    state: &S,
    allow_model_download: bool,
) -> Option<StartTranscriptionRequest> {
    let screen = state.transcription();
    if screen.busy() {
        return None;
    }
    let (Some(wav), Some(options), Some(window)) =
        (screen.wav.clone(), screen.options(), state.handle())
    else {
        return None;
    };
    Some(StartTranscriptionRequest {
        wav_path: wav,
        options,
        allow_model_download,
        callbacks: job_events::callbacks(&window),
    })
}

/// Asks before transcribing the WAV again in place of the run it has.
pub fn request_restart<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    let screen = state.transcription();
    let (Some(run), Some(options)) = (&screen.run, screen.options()) else {
        return;
    };
    let path = run.path.clone();
    let (question, confirm) = messages::restart_question(run.stage, &options);
    state.ask(Confirmation::new(
        question,
        confirm,
        move |state: &mut S, _| restart(state, path, false),
    ));
}

fn restart<S: TranscriptionHost>(state: &mut S, path: PathBuf, allow_model_download: bool) {
    if state.transcription().run_path() != Some(&path) {
        return;
    }
    let Some(request) = start_request(state, allow_model_download) else {
        return;
    };
    let run = path.clone();
    let options = request.options.clone();
    request_job(
        state,
        move |asr| asr.restart(&run, request),
        move |state, restarted| match restarted {
            Ok(()) => state.transcription_mut().follow_job(path, options),
            Err(error) => refused(state, error, move |state, _| restart(state, path, true)),
        },
    );
}

pub fn resume<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    resume_with(state, false);
}

fn resume_with<S: TranscriptionHost>(state: &mut S, allow_model_download: bool) {
    let screen = state.transcription();
    if screen.busy() {
        return;
    }
    let (Some(path), Some(window)) = (screen.run_path(), state.handle()) else {
        return;
    };
    let request = ResumeTranscriptionRequest {
        run_state_path: path.clone(),
        allow_model_download,
        callbacks: job_events::callbacks(&window),
    };
    request_job(
        state,
        move |asr| asr.resume(request),
        |state, resumed| {
            if let Err(error) = resumed {
                refused(state, error, |state, _| resume_with(state, true));
            }
        },
    );
}

pub fn cancel<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    let result = state.transcription().asr.cancel();
    state.report(result);
}

/// Shows the job's chunks instead of its text, or its text again.
pub fn show_chunks<S: TranscriptionHost>(state: &mut S, chunks: bool) {
    state.transcription_mut().show_chunks = chunks;
}

pub fn export_txt<S: TranscriptionHost>(state: &mut S, tx: &mut Tx) {
    let screen = state.transcription();
    let Some(text) = screen.transcript.clone() else {
        return;
    };
    let file_name = screen
        .wav
        .as_deref()
        .and_then(|path| path.file_stem())
        .and_then(|stem| stem.to_str())
        .map(|stem| format!("{stem}.txt"));
    tx.save_file(
        FileDialogOptions {
            title: "Esporta trascrizione".into(),
            file_name,
            ..Default::default()
        }
        .filter("Testo", &["txt"]),
        move |state: &mut S, answer, _| match answer {
            Ok(Some(path)) => write_text(state, path, text),
            Ok(None) => {}
            Err(error) => state.fail(error),
        },
    );
}

fn write_text<S: TranscriptionHost>(state: &mut S, path: PathBuf, text: String) {
    state.background(
        move || {
            std::fs::write(&path, text)
                .map_err(|error| AppError::io_path("export transcript", path, error))
        },
        |state, written, _| match written {
            Ok(()) => state.say("Testo esportato."),
            Err(error) => state.fail(error),
        },
    );
}

pub fn copy<S: TranscriptionHost>(state: &mut S, tx: &mut Tx) {
    if let Some(text) = &state.transcription().transcript {
        tx.copy_then(text, |state: &mut S, result, _| match result {
            Ok(()) => state.say("Testo copiato."),
            Err(error) => state.fail(error),
        });
    }
}

pub fn open_txt<S: TranscriptionHost>(state: &mut S, tx: &mut Tx) {
    if let Some(path) = state.transcription().run_path() {
        let result = tx.open_path(final_text_path(path));
        state.report(result);
    }
}
