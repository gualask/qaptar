//! The choice of the WAV to transcribe.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use rune::{FileDialogOptions, Tx};

use super::{TranscriptionHost, runs_handlers};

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
                runs_handlers::select_run(state, run);
                state.transcription_mut().wav = Some(path);
            }
            Ok(None) => {}
            Err(error) => state.fail(error),
        },
    );
}

pub fn open_wav<S: TranscriptionHost>(state: &mut S, tx: &mut Tx) {
    if let Some(path) = &state.transcription().wav {
        let result = tx.open_path(path);
        state.report(result);
    }
}

pub fn use_last_recording<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    if let Some(path) = state.last_recording().map(Path::to_path_buf) {
        select_wav(state, path);
    }
}
