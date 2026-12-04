//! What every screen shares: colours, widgets, the confirmation step and the
//! texts of errors. Generic over the app's state through `UiHost`.

pub mod errors;

use std::path::Path;

use rune::{AppHandle, Color, El, TextStyle, Tx, col, oklch, row, text};

use errors::UserText;

/// What the shared widgets and the screens ask of the app's state.
pub trait UiHost: Sized + 'static {
    /// The running app, to update the state from other threads.
    fn handle(&self) -> Option<AppHandle<Self>>;
    fn message_mut(&mut self) -> &mut Option<String>;
    fn confirmation_mut(&mut self) -> &mut Option<Confirmation<Self>>;
    /// A recording or a transcription is running.
    fn busy(&self) -> bool;

    fn say(&mut self, text: impl Into<String>) {
        *self.message_mut() = Some(text.into());
    }

    /// Shows the failure, or clears the message on success.
    fn report<E: UserText>(&mut self, result: Result<(), E>) {
        *self.message_mut() = result.err().map(|error| error.user_text());
    }

    fn fail(&mut self, error: impl UserText) {
        self.say(error.user_text());
    }

    /// Asks the user to confirm before `confirmation` runs.
    fn ask(&mut self, confirmation: Confirmation<Self>) {
        *self.confirmation_mut() = Some(confirmation);
    }
}

type ConfirmedRun<S> = Box<dyn FnOnce(&mut S, &mut Tx)>;

/// An operation that runs only once the user confirms it, and only while
/// nothing else is running.
pub struct Confirmation<S> {
    message: String,
    confirm: &'static str,
    run: ConfirmedRun<S>,
}

impl<S: UiHost> Confirmation<S> {
    pub fn new(
        message: impl Into<String>,
        confirm: &'static str,
        run: impl FnOnce(&mut S, &mut Tx) + 'static,
    ) -> Self {
        Self {
            message: message.into(),
            confirm,
            run: Box::new(run),
        }
    }

    pub fn render(&self, idle: bool) -> El {
        panel("Conferma operazione")
            .child(label(&self.message).wrap())
            .child(
                row()
                    .gap(8.)
                    .child(button("Annulla operazione", true, |state: &mut S, _| {
                        *state.confirmation_mut() = None
                    }))
                    .child(button(self.confirm, idle, confirm::<S>)),
            )
    }
}

fn confirm<S: UiHost>(state: &mut S, tx: &mut Tx) {
    let Some(confirmation) = state.confirmation_mut().take() else {
        return;
    };
    if state.busy() {
        state.say("Ferma le operazioni prima di procedere.");
        return;
    }
    (confirmation.run)(state, tx);
}

pub fn background() -> Color {
    oklch(0.158, 0.025, 258.)
}
pub fn surface() -> Color {
    oklch(0.205, 0.028, 258.)
}
pub fn outline() -> Color {
    oklch(0.31, 0.03, 258.)
}
pub fn accent() -> Color {
    oklch(0.73, 0.17, 162.)
}

pub fn card() -> El {
    col()
        .w_full()
        .gap(10.)
        .padding(14.)
        .radius(12.)
        .fill(surface())
        .border(1., outline())
}

pub fn panel(title: &str) -> El {
    card().child(
        text(title)
            .font(TextStyle::new(17., 640.))
            .color(Color::WHITE),
    )
}

pub fn heading(title: &str) -> El {
    text(title)
        .font(TextStyle::new(25., 670.))
        .color(Color::WHITE)
}

pub fn button<S: 'static>(
    title: impl Into<String>,
    enabled: bool,
    action_fn: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    action(title, enabled, false, action_fn)
}

pub fn action<S: 'static>(
    title: impl Into<String>,
    enabled: bool,
    primary: bool,
    action_fn: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let title = title.into();
    let fill = match (enabled, primary) {
        (true, true) => accent(),
        (true, false) => oklch(0.29, 0.035, 258.),
        (false, _) => surface(),
    };
    let ink = match (enabled, primary) {
        (true, true) => background(),
        (true, false) => oklch(0.94, 0.014, 255.),
        (false, _) => oklch(0.65, 0.035, 258.),
    };
    let control = row()
        .key(title.clone())
        .role("button")
        .label(title.clone())
        .focusable(enabled)
        .disabled(!enabled)
        .center_y()
        .h(34.)
        .padding(8.)
        .radius(7.)
        .fill(fill)
        .focus_ring(2., 2., accent())
        .child(text(title).font(TextStyle::new(13., 590.)).color(ink));
    if enabled {
        control.on_press_tx(action_fn)
    } else {
        control
    }
}

pub fn muted(value: impl Into<String>) -> El {
    text(value)
        .font(TextStyle::new(12., 450.))
        .color(oklch(0.73, 0.035, 255.))
}

pub fn label(value: impl Into<String>) -> El {
    text(value)
        .font(TextStyle::new(13., 450.))
        .color(oklch(0.94, 0.014, 255.))
}

/// The file name of a path, for lists.
pub fn name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
        .to_owned()
}
