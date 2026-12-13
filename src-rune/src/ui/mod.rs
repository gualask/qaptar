//! What every screen shares: colours, widgets, the confirmation step and the
//! texts of errors. Generic over the app's state through `UiHost`.

pub mod background;
pub mod buttons;
pub mod errors;
pub mod layout;
pub mod menu_chip;
pub mod select_chip;
pub mod theme;
pub mod widgets;

use qaptar_core::shared::kernel::error::AppResult;
use rune::{AppHandle, El, Tx, row};
use rune_kit::Dialog;

use background::Requests;
use buttons::{button, danger_button, primary_button};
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

    /// Runs `work`, which may wait on a disk or a device, off the window's
    /// thread, then hands its answer to `answered` on it.
    fn background<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> AppResult<T> + Send + 'static,
        answered: impl FnOnce(&mut Self, AppResult<T>, &mut Tx) + Send + 'static,
    ) {
        if let Some(window) = self.handle() {
            background::run(work, move |answer| {
                window.update(move |state, tx| answered(state, answer, tx))
            });
        }
    }

    /// `background` for a request that replaces the earlier ones of its kind:
    /// `answered` gets the answer only while the request is the last one.
    fn background_last<T: Send + 'static>(
        &mut self,
        requests: fn(&mut Self) -> &mut Requests,
        work: impl FnOnce() -> AppResult<T> + Send + 'static,
        answered: impl FnOnce(&mut Self, AppResult<T>, &mut Tx) + Send + 'static,
    ) {
        if self.handle().is_none() {
            return;
        }
        let request = requests(self).open();
        self.background(work, move |state, answer, tx| {
            if requests(state).settle(request) {
                answered(state, answer, tx);
            }
        });
    }
}

type ConfirmedRun<S> = Box<dyn FnOnce(&mut S, &mut Tx)>;

/// An operation that runs only once the user confirms it, and only while
/// nothing else is running.
pub struct Confirmation<S> {
    message: String,
    confirm: &'static str,
    run: ConfirmedRun<S>,
    /// Whether the operation stops or deletes something.
    destructive: bool,
    /// Another way forward, offered beside the confirmation.
    alternative: Option<(&'static str, ConfirmedRun<S>)>,
}

impl<S: UiHost> Confirmation<S> {
    /// An operation that stops or deletes something.
    pub fn new(
        message: impl Into<String>,
        confirm: &'static str,
        run: impl FnOnce(&mut S, &mut Tx) + 'static,
    ) -> Self {
        Self {
            message: message.into(),
            confirm,
            run: Box::new(run),
            destructive: true,
            alternative: None,
        }
    }

    /// An operation that neither stops nor deletes anything.
    pub fn offer(
        message: impl Into<String>,
        confirm: &'static str,
        run: impl FnOnce(&mut S, &mut Tx) + 'static,
    ) -> Self {
        Self {
            destructive: false,
            ..Self::new(message, confirm, run)
        }
    }

    pub fn or(mut self, label: &'static str, run: impl FnOnce(&mut S, &mut Tx) + 'static) -> Self {
        self.alternative = Some((label, Box::new(run)));
        self
    }

    /// The confirmation as a dialog over the screen, in `layer`.
    pub fn render(&self, idle: bool, layer: &mut Vec<El>) {
        let mut actions = row()
            .key("actions")
            .w_full()
            .justify_end()
            .gap(8.)
            .padding(16.)
            .child(button("Annulla", true, |state: &mut S, _| {
                *state.confirmation_mut() = None
            }));
        if let Some((label, _)) = &self.alternative {
            actions = actions.child(button(*label, idle, alternative::<S>));
        }
        actions = actions.child(if self.destructive {
            danger_button(self.confirm, idle, confirm::<S>)
        } else {
            primary_button(self.confirm, idle, confirm::<S>)
        });
        Dialog::new("confirmation", "Conferma operazione")
            .description(self.message.clone())
            .fit()
            .width(440.)
            .open(true)
            .close_label("Annulla")
            .on_close(|state: &mut S| *state.confirmation_mut() = None)
            .child(actions)
            .build(theme::kit(), layer);
    }
}

fn confirm<S: UiHost>(state: &mut S, tx: &mut Tx) {
    if let Some(confirmation) = take_when_idle(state) {
        (confirmation.run)(state, tx);
    }
}

fn alternative<S: UiHost>(state: &mut S, tx: &mut Tx) {
    if let Some((_, run)) = take_when_idle(state).and_then(|c| c.alternative) {
        run(state, tx);
    }
}

fn take_when_idle<S: UiHost>(state: &mut S) -> Option<Confirmation<S>> {
    let confirmation = state.confirmation_mut().take()?;
    if state.busy() {
        state.say("Ferma le operazioni prima di procedere.");
        return None;
    }
    Some(confirmation)
}
