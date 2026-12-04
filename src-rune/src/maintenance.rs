use std::path::PathBuf;

use rune::{FileDialogOptions, Tx};

use crate::state::State;

pub enum Action {
    DeleteRun(PathBuf),
    RestartRun(PathBuf),
    CleanRuns,
    RepairWav(PathBuf),
    ResetSettings,
}

pub fn choose_wav(_: &mut State, tx: &mut Tx) {
    tx.open_file(
        FileDialogOptions {
            title: "Scegli un WAV da riparare".into(),
            ..Default::default()
        }
        .filter("Audio WAV", &["wav"]),
        |state: &mut State, outcome, _| match outcome {
            Ok(Some(path)) => state.confirmation = Some(Action::RepairWav(path)),
            Ok(None) => {}
            Err(error) => state.message = Some(error.to_string()),
        },
    );
}

pub fn open_runs(state: &mut State, tx: &mut Tx) {
    let result = state
        .asr
        .prepare_runs_dir()
        .map_err(|error| error.to_string())
        .and_then(|dir| tx.open_path(dir).map_err(|error| error.to_string()));
    state.report(result);
}

pub fn release_model(state: &mut State, _: &mut Tx) {
    if !state.transcribing() {
        state.message = Some(match state.asr.release_resources() {
            Ok(()) => "Modello rilasciato dalla memoria.".into(),
            Err(error) => error.to_string(),
        });
    }
}

pub fn confirm(state: &mut State, tx: &mut Tx) {
    let Some(action) = state.confirmation.take() else {
        return;
    };
    if state.recording_active() || state.transcribing() {
        state.message = Some("Ferma le operazioni prima di procedere.".into());
        return;
    }
    let outcome = match action {
        Action::DeleteRun(path) => delete_run(state, path),
        Action::RestartRun(path) => return crate::transcription::restart(state, tx, path),
        Action::CleanRuns => clean_runs(state),
        Action::RepairWav(path) => state
            .wav_tools
            .repair_in_place(&path)
            .map(|_| format!("WAV riparato · {}", path.display()))
            .map_err(|error| error.to_string()),
        Action::ResetSettings => reset_settings(state),
    };
    state.message = Some(outcome.unwrap_or_else(|error| error));
}

fn delete_run(state: &mut State, path: PathBuf) -> Result<String, String> {
    let result = state.asr.delete_run(&path);
    refresh_after_removal(state);
    result
        .map(|_| "Lavoro eliminato.".into())
        .map_err(|error| error.to_string())
}

fn clean_runs(state: &mut State) -> Result<String, String> {
    let result = state.asr.clean_runs();
    refresh_after_removal(state);
    result
        .map(|count| format!("Lavori eliminati: {count}."))
        .map_err(|error| error.to_string())
}

fn refresh_after_removal(state: &mut State) {
    if let Some(path) = state.run.clone() {
        if state.asr.run_exists(&path) {
            state.select_run(path);
        } else {
            state.run = None;
            state.run_needs_recovery = false;
            state.transcript = None;
            state.chunks.clear();
            state.show_chunks = false;
        }
    }
    state.refresh_runs();
}

fn reset_settings(state: &mut State) -> Result<String, String> {
    let preferences = state.settings.as_ref().ok_or("Profilo non disponibile.")?;
    state
        .recorder
        .reset_preferences()
        .map_err(|error| error.to_string())?;
    preferences
        .transcription
        .reset()
        .map_err(|error| error.to_string())?;
    state.session_transcription = None;
    state.pending_gains = None;
    Ok("Impostazioni ripristinate.".into())
}
