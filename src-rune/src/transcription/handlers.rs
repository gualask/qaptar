use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use qaptar_core::shared::kernel::error::{AppError, AppResult};
use qaptar_core::transcription::{
    RestartOutcome, ResumeTranscriptionRequest, StartOutcome, StartTranscriptionRequest,
    TranscriptionService,
    domain::{KEEP_RECENT_RUNS, final_text_path},
};
use rune::{FileDialogOptions, Tx};

use super::{Progress, TranscriptionHost, job_events, model_handlers};
use crate::ui::Confirmation;

pub fn choose_wav<S: TranscriptionHost>(_: &mut S, tx: &mut Tx) {
    tx.open_file(
        FileDialogOptions {
            title: "Scegli un WAV".into(),
            ..Default::default()
        }
        .filter("Audio WAV", &["wav"]),
        |state: &mut S, answer, _| {
            if state.transcription().busy() {
                return;
            }
            match answer {
                Ok(Some(path)) => select_wav(state, path),
                Ok(None) => {}
                Err(error) => state.fail(error),
            }
        },
    );
}

/// Shows a WAV at once, and its run when it turns out to have one.
pub fn select_wav<S: TranscriptionHost>(state: &mut S, path: PathBuf) {
    *state.message_mut() = None;
    let screen = state.transcription_mut();
    screen.show_wav(path.clone());
    if !screen.has_profile {
        return;
    }
    let asr = Arc::clone(&screen.asr);
    let wav = path.clone();
    state.background_last(
        |state| &mut state.transcription_mut().run_lookup,
        move || asr.run_for_wav(&wav),
        |state, run, _| match run {
            Ok(Some(run)) => {
                select_run(state, run);
                state.transcription_mut().wav = Some(path);
            }
            Ok(None) => {}
            Err(error) => state.fail(error),
        },
    );
}

pub fn select_run<S: TranscriptionHost>(state: &mut S, path: PathBuf) {
    let result = state.transcription_mut().select_run(path);
    state.report(result);
}

pub fn use_last_recording<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    if let Some(path) = state.last_recording().map(Path::to_path_buf) {
        select_wav(state, path);
    }
}

/// Shows the job's chunks instead of its text, or its text again.
pub fn show_chunks<S: TranscriptionHost>(state: &mut S, chunks: bool) {
    state.transcription_mut().show_chunks = chunks;
}

pub fn start<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    start_with(state, false);
}

fn start_with<S: TranscriptionHost>(state: &mut S, allow_model_download: bool) {
    let Some(request) = start_request(state, allow_model_download) else {
        return;
    };
    request_job(
        state,
        move |asr| asr.start(request),
        |state, started| match started {
            Ok(StartOutcome::Started { run_state_path }) => {
                state.transcription_mut().follow_job(run_state_path);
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

/// A new run for the selected WAV, with the session's options or the saved ones.
fn start_request<S: TranscriptionHost>(
    state: &S,
    allow_model_download: bool,
) -> Option<StartTranscriptionRequest> {
    let screen = state.transcription();
    if screen.busy() {
        return None;
    }
    let (Some(wav), Some(options), Some(window)) =
        (screen.wav.clone(), screen.defaults(), state.handle())
    else {
        return None;
    };
    let (progress, download, chunk, finished) = job_events::callbacks(&window);
    Some(StartTranscriptionRequest {
        wav_path: wav,
        options,
        allow_model_download,
        on_started: None,
        on_progress: Some(progress),
        on_model_download: Some(download),
        on_event: Some(job_events::event_callback(&window)),
        on_chunk: Some(chunk),
        on_finished: Some(finished),
    })
}

pub fn request_restart<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    let screen = state.transcription();
    if screen.run_needs_recovery
        && let Some(path) = screen.run.clone()
    {
        state.ask(Confirmation::new(
            "Il checkpoint e gli eventuali risultati verranno conservati nella cartella \
             recovery. Qaptar avvierà una nuova trascrizione dallo stesso WAV.",
            "Archivia e trascrivi",
            move |state: &mut S, _| restart(state, path, false),
        ));
    }
}

fn restart<S: TranscriptionHost>(state: &mut S, path: PathBuf, allow_model_download: bool) {
    let screen = state.transcription();
    if !screen.run_needs_recovery || screen.run.as_ref() != Some(&path) {
        return;
    }
    let Some(request) = start_request(state, allow_model_download) else {
        return;
    };
    let run = path.clone();
    request_job(
        state,
        move |asr| asr.restart(&run, request),
        move |state, restarted| match restarted {
            Ok(RestartOutcome::Intact) => select_run(state, path),
            Ok(RestartOutcome::Restarted { archive }) => {
                let screen = state.transcription_mut();
                if !screen.follow_job(path) {
                    return;
                }
                match screen.refresh_runs() {
                    Ok(()) => state.say(format!("Checkpoint archiviato in {}.", archive.display())),
                    Err(error) => state.fail(error),
                }
            }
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
    let (Some(path), Some(window)) = (screen.run.clone(), state.handle()) else {
        return;
    };
    let (progress, download, chunk, finished) = job_events::callbacks(&window);
    let request = ResumeTranscriptionRequest {
        run_state_path: path,
        allow_model_download,
        on_started: None,
        on_progress: Some(progress),
        on_model_download: Some(download),
        on_event: Some(job_events::event_callback(&window)),
        on_chunk: Some(chunk),
        on_finished: Some(finished),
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

pub fn cancel<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    let result = state.transcription().asr.cancel();
    state.report(result);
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
    if let Some(path) = &state.transcription().run {
        let result = tx.open_path(final_text_path(path));
        state.report(result);
    }
}

pub fn open_runs<S: TranscriptionHost>(state: &mut S, tx: &mut Tx) {
    match state.transcription().asr.prepare_runs_dir() {
        Ok(dir) => {
            let result = tx.open_path(dir);
            state.report(result);
        }
        Err(error) => state.fail(error),
    }
}

pub fn release_model<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    if state.transcription().busy() {
        return;
    }
    match state.transcription().asr.release_resources() {
        Ok(()) => state.say("Modello rilasciato dalla memoria."),
        Err(error) => state.fail(error),
    }
}

pub fn request_delete_run<S: TranscriptionHost>(state: &mut S, path: PathBuf) {
    state.ask(Confirmation::new(
        "Eliminare il checkpoint e il TXT di questo lavoro? Il WAV resta nella cartella di \
         registrazione.",
        "Elimina lavoro",
        move |state: &mut S, _| {
            let result = state.transcription().asr.delete_run(&path);
            removed(state, result.map(|()| "Lavoro eliminato.".into()));
        },
    ));
}

pub fn request_clean_runs<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    state.ask(Confirmation::new(
        format!(
            "Eliminare checkpoint e TXT dei lavori più vecchi e conservare gli ultimi \
             {KEEP_RECENT_RUNS}? I WAV restano nelle cartelle di registrazione."
        ),
        "Pulisci lavori",
        |state: &mut S, _| {
            let result = state.transcription().asr.clean_runs();
            removed(
                state,
                result.map(|count| format!("Lavori eliminati: {count}.")),
            );
        },
    ));
}

/// Reports a deletion, after updating the runs it changed.
fn removed<S: TranscriptionHost>(state: &mut S, outcome: AppResult<String>) {
    let refreshed = state.transcription_mut().refresh_after_removal();
    match (outcome, refreshed) {
        (Err(error), _) | (Ok(_), Err(error)) => state.fail(error),
        (Ok(message), Ok(())) => state.say(message),
    }
}
