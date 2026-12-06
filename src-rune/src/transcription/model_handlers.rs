//! The model list's actions: choose a variant, download it, look for it in
//! a folder, and the question a job asks when its variant is missing.

use std::sync::Arc;

use qaptar_core::shared::kernel::error::AppError;
use qaptar_core::transcription::{
    ModelJob, ModelJobOutcome, ModelJobRequest, ModelProgress,
    domain::{ModelError, ParakeetPrecisionOverride, ParakeetResolvedPrecision},
};
use rune::{FileDialogOptions, Tx};

use super::{Progress, TranscriptionHost, messages};
use crate::ui::Confirmation;

/// Makes the variant the one new runs use, once the settings are applied.
pub fn use_variant<S: TranscriptionHost>(state: &mut S, precision: ParakeetResolvedPrecision) {
    if let Some(draft) = &mut state.transcription_mut().draft {
        draft.transcription.parakeet_tdt.precision_override = match precision {
            ParakeetResolvedPrecision::Balanced => ParakeetPrecisionOverride::Balanced,
            ParakeetResolvedPrecision::Quality => ParakeetPrecisionOverride::Quality,
        };
    }
}

pub fn download<S: TranscriptionHost>(state: &mut S, precision: ParakeetResolvedPrecision) {
    run(state, ModelJob::Download(precision));
}

pub fn choose_folder<S: TranscriptionHost>(_: &mut S, tx: &mut Tx) {
    tx.open_folder(
        FileDialogOptions {
            title: "Cartella con il modello".into(),
            ..Default::default()
        },
        |state: &mut S, answer, _| match answer {
            Ok(Some(dir)) => run(state, ModelJob::Scan(dir)),
            Ok(None) => {}
            Err(error) => state.fail(error),
        },
    );
}

/// When `error` says the job's variant is missing, asks whether to
/// download it, with `retry` as the job that may download, or to look for
/// it in a folder; `false` for any other error.
pub fn ask_for_missing<S: TranscriptionHost>(
    state: &mut S,
    error: &AppError,
    retry: impl FnOnce(&mut S, &mut Tx) + 'static,
) -> bool {
    let Some(ModelError::Missing(precision)) = error.rule::<ModelError>() else {
        return false;
    };
    let size = state
        .transcription()
        .asr
        .model_status()
        .iter()
        .find(|status| status.precision == *precision)
        .map_or(0, |status| status.total_bytes);
    state.ask(
        Confirmation::offer(
            messages::missing_model_question(*precision, size),
            "Scarica",
            retry,
        )
        .or("Scegli cartella…", choose_folder::<S>),
    );
    true
}

fn run<S: TranscriptionHost>(state: &mut S, job: ModelJob) {
    let Some(window) = state.handle() else {
        return;
    };
    let scan = matches!(job, ModelJob::Scan(_));
    let handle = window.clone();
    let on_progress = Arc::new(move |progress: ModelProgress| {
        handle.update(move |state: &mut S, _| {
            let screen = state.transcription_mut();
            if screen.model_job.is_some() {
                screen.progress = Some(if scan {
                    Progress::Scan(progress)
                } else {
                    Progress::Download(progress)
                });
            }
        });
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

fn finished<S: TranscriptionHost>(state: &mut S, outcome: ModelJobOutcome) {
    let screen = state.transcription_mut();
    screen.model_job = None;
    screen.progress = None;
    screen.refresh_models();
    state.say(messages::model_job_text(&outcome));
}
