//! The models' actions: check which are on the computer, download one, look
//! for them in a folder, free their memory, and the question a job asks when
//! its model is missing.

use std::sync::Arc;

use qaptar_core::shared::kernel::error::AppError;
use qaptar_core::transcription::{
    ModelJob, ModelJobOutcome, ModelJobRequest, ModelProgress,
    domain::{ModelError, TranscriptionModel, catalog_file},
};
use rune::{FileDialogOptions, Tx};

use super::{Progress, TranscriptionHost, messages};
use crate::ui::Confirmation;

/// Checks again which models are on the computer.
pub fn refresh_models<S: TranscriptionHost>(state: &mut S) {
    let asr = Arc::clone(&state.transcription().asr);
    state.background_last(
        |state| &mut state.transcription_mut().models_request,
        move || Ok(asr.model_status()),
        |state, models, _| match models {
            Ok(models) => state.transcription_mut().models = models,
            Err(error) => state.fail(error),
        },
    );
}

pub fn download<S: TranscriptionHost>(state: &mut S, model: TranscriptionModel) {
    run(state, ModelJob::Download(model));
}

pub fn choose_folder<S: TranscriptionHost>(_: &mut S, tx: &mut Tx) {
    tx.open_folder(
        FileDialogOptions {
            title: "Cartella in cui cercare".into(),
            ..Default::default()
        },
        |state: &mut S, answer, _| match answer {
            Ok(Some(dir)) => run(state, ModelJob::Scan(dir)),
            Ok(None) => {}
            Err(error) => state.fail(error),
        },
    );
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

/// When `error` says a file the job needs is missing, asks whether to
/// download it, with `retry` as the job that may download, or to look for
/// it in a folder; `false` for any other error.
pub fn ask_for_missing<S: TranscriptionHost>(
    state: &mut S,
    error: &AppError,
    retry: impl FnOnce(&mut S, &mut Tx) + 'static,
) -> bool {
    let Some(ModelError::Missing(item)) = error.rule::<ModelError>() else {
        return false;
    };
    let question = messages::missing_file_question(*item, catalog_file(*item).size);
    state.ask(
        Confirmation::offer(question, "Scarica", retry).or("Scegli cartella…", choose_folder::<S>),
    );
    true
}

fn run<S: TranscriptionHost>(state: &mut S, job: ModelJob) {
    let Some(window) = state.handle() else {
        return;
    };
    let shown: fn(ModelProgress) -> Progress = match job {
        ModelJob::Download(_) => Progress::Download,
        ModelJob::Scan(_) => Progress::Scan,
    };
    let handle = window.clone();
    let on_progress = Arc::new(move |progress: ModelProgress| {
        handle.update(move |state: &mut S, _| progressed(state, shown(progress)));
    });
    let on_finished = Arc::new(move |outcome: ModelJobOutcome| {
        window.update(move |state: &mut S, _| finished(state, outcome));
    });
    let result = state.transcription().asr.start_model_job(ModelJobRequest {
        job: job.clone(),
        on_progress: Some(on_progress),
        on_finished: Some(on_finished),
    });
    match result {
        Ok(()) => {
            let screen = state.transcription_mut();
            screen.model_job = Some(job);
            screen.progress = Some(Progress::Preparing);
            *state.message_mut() = None;
        }
        Err(error) => state.fail(error),
    }
}

/// Shows how far the job has gone, unless it has ended meanwhile.
fn progressed<S: TranscriptionHost>(state: &mut S, progress: Progress) {
    let screen = state.transcription_mut();
    if screen.model_job.is_some() {
        screen.progress = Some(progress);
    }
}

fn finished<S: TranscriptionHost>(state: &mut S, outcome: ModelJobOutcome) {
    let screen = state.transcription_mut();
    screen.model_job = None;
    screen.progress = None;
    refresh_models(state);
    state.say(messages::model_job_text(&outcome));
}
