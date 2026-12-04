use super::{RecordingHost, capture_target_view, handlers, levels, messages};
use crate::ui::{action, button, card, heading, label, muted, panel};
use qaptar_core::recording::{
    RecordingState,
    domain::{AudioProfile, CaptureMode, MicMode},
};
use rune::{El, col, row};

pub fn sidebar<S: RecordingHost>(state: &S) -> El {
    let screen = state.recording();
    let Some(settings) = screen
        .preferences
        .as_ref()
        .map(|preferences| preferences.get())
    else {
        return col();
    };
    let adjustable = !screen.active();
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
                move |state: &mut S, _| handlers::set_profile(state, profile),
            )
            .w_full(),
        );
    }
    let description = match settings.profile {
        AudioProfile::Standard => "48 kHz · Stereo · PCM16",
        AudioProfile::Studio => "48 kHz · Stereo · Float32",
        AudioProfile::Speech => "16 kHz · Mono · PCM16",
    };
    let capabilities = screen.capabilities;
    let source = if capabilities.app_capture || capabilities.output_device_choice {
        capture_target_view::sidebar::<S>(screen, adjustable)
    } else {
        label("Audio di sistema")
    };
    let microphone = if capabilities.app_capture {
        capture_target_view::microphone::<S>(screen, adjustable)
    } else {
        let on = settings.mic_mode.effective_for(&CaptureMode::SystemMix) != MicMode::Off;
        system_mix_microphone::<S>(on, adjustable)
    };
    col()
        .gap(4.)
        .w_full()
        .child(source)
        .child(muted("Profilo WAV"))
        .child(profiles)
        .child(muted(description))
        .child(muted("Microfono"))
        .child(microphone)
}

fn system_mix_microphone<S: RecordingHost>(on: bool, adjustable: bool) -> El {
    row()
        .gap(6.)
        .child(action("Spento", adjustable, !on, |state: &mut S, _| {
            handlers::set_mic(state, MicMode::Off)
        }))
        .child(action("Acceso", adjustable, on, |state: &mut S, _| {
            handlers::set_mic(state, MicMode::On)
        }))
}

pub fn render<S: RecordingHost>(state: &S) -> El {
    let screen = state.recording();
    let active = screen.active();
    let elapsed = screen.live.elapsed;
    let can_record = screen.can_record();
    let can_configure = screen.preferences.is_some();
    let (status, primary) = match &screen.state {
        RecordingState::Idle => (
            "Pronto".into(),
            action("Registra", can_record, true, handlers::start::<S>),
        ),
        RecordingState::Starting { .. } => (
            match &screen.recording_app {
                Some(app) => format!("In attesa dell'audio di {app}…"),
                None => "Avvio in corso…".into(),
            },
            action("Stop", true, true, handlers::stop::<S>),
        ),
        RecordingState::Recording { .. } => (
            "Registrazione in corso".into(),
            action("Stop", true, true, handlers::stop::<S>),
        ),
        RecordingState::Stopping { .. } => (
            "Salvataggio WAV…".into(),
            action("Stop", false, true, handlers::stop::<S>),
        ),
        RecordingState::Error { failure } => (
            messages::failure_text(failure),
            action("Registra", can_record, true, handlers::start::<S>),
        ),
    };
    let output = screen.recorder.output_dir();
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
                            !active && can_configure,
                            handlers::choose_output::<S>,
                        ))
                        .child(button(
                            "Apri cartella",
                            can_configure,
                            handlers::open_output::<S>,
                        )),
                ),
        );
    if matches!(screen.state, RecordingState::Error { .. }) {
        body = body.child(button("Azzera errore", true, handlers::reset::<S>));
    }
    if !active && matches!(screen.capture_mode(), CaptureMode::App { .. }) {
        body = body.child(capture_target_view::app_picker::<S>(screen));
    }
    if !active && let Some(path) = &screen.last_recording {
        let filename = path.file_name().unwrap_or(path.as_os_str());
        body = body.child(
            card()
                .child(muted("Ultimo WAV salvato"))
                .child(label(filename.to_string_lossy()).wrap().selectable(true))
                .child(
                    row()
                        .gap(6.)
                        .flex_wrap()
                        .child(button(
                            "Mostra nel Finder",
                            true,
                            handlers::reveal_last::<S>,
                        ))
                        .child(button(
                            "Trascrivi",
                            state.can_transcribe(),
                            handlers::transcribe_last::<S>,
                        )),
                ),
        );
    }
    body.child(
        panel("Livelli audio").child(levels::chart(screen)).child(
            row()
                .gap(16.)
                .flex_wrap()
                .child(levels::channel::<S>(screen, 0, "Sistema"))
                .child(levels::channel::<S>(screen, 1, "Microfono")),
        ),
    )
}

/// The maintenance entry that repairs a WAV left unfinished.
pub fn repair_button<S: RecordingHost>(idle: bool) -> El {
    button("Ripara WAV…", idle, handlers::choose_wav_to_repair::<S>)
}
