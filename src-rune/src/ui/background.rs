//! Work that may wait on a disk or a device, kept off the window's thread: a
//! network folder that does not answer must not freeze the window.
//!
//! Each piece of work has its own thread. `rune::Latest` shares four workers
//! in the whole app, and that folder could hold them all.

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    thread,
};

use qaptar_core::shared::kernel::{
    error::{AppError, AppResult},
    panic::panic_payload_to_string,
};

/// The requests of one kind, of which only the last one's answer counts.
#[derive(Default)]
pub struct Requests {
    last: u64,
    waiting: bool,
}

impl Requests {
    /// The last request has no answer yet.
    pub fn waiting(&self) -> bool {
        self.waiting
    }

    /// Gives up the answer still awaited: nobody needs it any more.
    pub fn forget(&mut self) {
        self.waiting = false;
    }

    /// Makes a new request the awaited one, returning its number.
    pub(super) fn open(&mut self) -> u64 {
        self.last += 1;
        self.waiting = true;
        self.last
    }

    /// Takes the answer to `request`; `false` when it is not the awaited one.
    pub(super) fn settle(&mut self, request: u64) -> bool {
        let awaited = self.waiting && request == self.last;
        if awaited {
            self.waiting = false;
        }
        awaited
    }
}

/// Runs `work` on its own thread and hands what it returns to `deliver`,
/// always: a panic becomes an error, so nobody waits for ever.
pub(super) fn run<T>(
    work: impl FnOnce() -> AppResult<T> + Send + 'static,
    deliver: impl FnOnce(AppResult<T>) + Send + 'static,
) {
    thread::spawn(move || {
        deliver(
            catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|panic| {
                let message = panic_payload_to_string(&*panic);
                Err(AppError::infrastructure(
                    "background work",
                    format!("panicked: {message}"),
                ))
            }),
        )
    });
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn only_the_answer_to_the_last_request_counts() {
        let mut requests = Requests::default();
        let first = requests.open();
        let second = requests.open();

        assert!(!requests.settle(first));
        assert!(requests.waiting(), "the second is still awaited");
        assert!(requests.settle(second));
        assert!(!requests.waiting());
        assert!(!requests.settle(second), "an answer counts once");
    }

    #[test]
    fn a_forgotten_request_gets_no_answer() {
        let mut requests = Requests::default();
        let forgotten = requests.open();
        requests.forget();

        assert!(!requests.waiting());
        assert!(!requests.settle(forgotten));
        let next = requests.open();
        assert!(requests.settle(next));
    }

    #[test]
    fn work_that_panics_still_answers() {
        let (answers, answered) = mpsc::channel();
        run(
            || -> AppResult<()> { panic!("broken device") },
            move |answer| answers.send(answer).unwrap(),
        );

        let error = answered.recv().unwrap().unwrap_err();
        assert!(error.to_string().contains("broken device"), "{error}");
    }
}
