mod levels;

use super::{action, button, card, heading, label, muted, panel, switch_workspace};
use crate::{
    recording,
    state::{State, Workspace},
    transcription,
};
use qaptar_core::recording::{
    RecordingState,
    domain::{AudioProfile, MicMode},
};
use rune::{El, col, row};

pub(super) fn sidebar(state: &State) -> El {
    let Some(settings) = state
        .settings
        .as_ref()
        .map(|settings| settings.recording.get())
    else {
        return col();
    };
    let adjustable = !state.recording_active();
    // In system mix, the old Auto value has always behaved as On.
    let microphone = settings.mic_mode != MicMode::Off;
    let mut profiles = col().gap(5.);
    for (profile, title) in [
        (AudioProfile::Speech, "Voce"),
        (AudioProfile::Standard, "Standard"),
        (AudioProfile::Studio, "Studio"),
    ] {
        profiles = profiles.child(
            action(
                title,
                adjustable,
                profile == settings.profile,
                move |state, _| {
                    if let Some(settings) = &state.settings {
                        let result = settings.recording.set_profile(profile);
                        state.report(result);
                    }
                },
            )
            .w_full(),
        );
    }
    let description = match settings.profile {
        AudioProfile::Standard => "48 kHz · Stereo · PCM16",
        AudioProfile::Studio => "48 kHz · Stereo · Float32",
        AudioProfile::Speech => "16 kHz · Mono · PCM16",
    };
    col()
        .gap(4.)
        .w_full()
        .child(label("Audio di sistema"))
        .child(muted("Profilo WAV"))
        .child(profiles)
        .child(muted(description))
        .child(muted("Microfono"))
        .child(
            row()
                .gap(6.)
                .child(action("Spento", adjustable, !microphone, |state, _| {
                    set_mic(state, MicMode::Off)
                }))
                .child(action("Acceso", adjustable, microphone, |state, _| {
                    set_mic(state, MicMode::On)
                })),
        )
}

pub(super) fn render(state: &State) -> El {
    let active = state.recording_active();
    let elapsed = state.live_recording.elapsed;
    let (status, primary) = match &state.recording {
        RecordingState::Idle => (
            "Pronto",
            action("Registra", state.settings.is_some(), true, recording::start),
        ),
        RecordingState::Starting { .. } => (
            "Avvio in corso…",
            action("Stop", true, true, recording::stop),
        ),
        RecordingState::Recording { .. } => (
            "Registrazione in corso",
            action("Stop", true, true, recording::stop),
        ),
        RecordingState::Stopping { .. } => (
            "Salvataggio WAV…",
            action("Stop", false, true, recording::stop),
        ),
        RecordingState::Error { message } => (
            message.as_str(),
            action("Registra", state.settings.is_some(), true, recording::start),
        ),
    };
    let output = state
        .settings
        .as_ref()
        .and_then(|settings| settings.recording.output_dir())
        .unwrap_or_else(|| std::env::temp_dir().join("qaptar"));
    let mut body = col()
        .gap(14.)
        .w_full()
        .child(
            row()
                .gap(12.)
                .center_y()
                .child(heading("Registrazione").grow(1.))
                .child(col().gap(2.).child(muted("Durata")).child(label(format!(
                    "{:02}:{:02}:{:02}",
                    elapsed / 3600,
                    elapsed / 60 % 60,
                    elapsed % 60
                ))))
                .child(primary),
        )
        .child(
            card()
                .child(label(status).wrap())
                .child(muted(output.display().to_string()).wrap())
                .child(
                    row()
                        .gap(6.)
                        .flex_wrap()
                        .child(button(
                            "Cambia cartella…",
                            !active && state.settings.is_some(),
                            recording::choose_output,
                        ))
                        .child(button(
                            "Apri cartella",
                            state.settings.is_some(),
                            recording::open_output,
                        )),
                ),
        );
    if matches!(state.recording, RecordingState::Error { .. }) {
        body = body.child(button("Azzera errore", true, recording::reset));
    }
    if !active && let Some(path) = &state.last_recording {
        let filename = path.file_name().unwrap_or(path.as_os_str());
        body = body.child(
            card()
                .child(muted("Ultimo WAV salvato"))
                .child(label(filename.to_string_lossy()).wrap().selectable(true))
                .child(
                    row()
                        .gap(6.)
                        .flex_wrap()
                        .child(button("Mostra nel Finder", true, |state, tx| {
                            if let Some(path) = &state.last_recording {
                                let result = tx.reveal_path(path);
                                state.report(result);
                            }
                        }))
                        .child(button(
                            "Trascrivi",
                            !state.transcribing && state.settings.is_some(),
                            transcribe_last_recording,
                        )),
                ),
        );
    }
    body.child(
        panel("Livelli audio").child(levels::chart(state)).child(
            row()
                .gap(16.)
                .flex_wrap()
                .child(levels::channel(state, 0, "Sistema"))
                .child(levels::channel(state, 1, "Microfono")),
        ),
    )
}

fn transcribe_last_recording(state: &mut State, tx: &mut rune::Tx) {
    if state.transcribing {
        return;
    }
    if let Some(path) = state.last_recording.clone() {
        switch_workspace(state, Workspace::Transcription);
        if state.wav.as_ref() != Some(&path) {
            state.select_wav(path);
        }
        if state.run.is_none() {
            transcription::start(state, tx);
        }
    }
}

fn set_mic(state: &mut State, mode: MicMode) {
    if let Some(settings) = &state.settings {
        let result = settings.recording.set_mic_mode(mode);
        state.report(result);
    }
}
