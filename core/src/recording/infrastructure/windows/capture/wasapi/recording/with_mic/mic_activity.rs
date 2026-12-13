use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::recording::infrastructure::windows::{
    audio_sessions::find_active_pid_on_default_capture_endpoint, com::ComMtaGuard,
};

const INTERVAL: Duration = Duration::from_millis(250);

/// What a check found: the process using the mic, if any, or why it failed.
pub(super) type MicCheck = Result<Option<u32>, String>;

/// The last completed check, until it is read.
type LatestCheck = Arc<Mutex<Option<MicCheck>>>;

/// Checks at intervals, on its own thread, which of some processes uses the
/// mic.
///
/// The capture thread only reads completed checks. Dropping the recorder
/// wakes the worker without waiting for an outstanding COM call.
pub(super) struct MicActivity {
    _stop: Sender<()>,
    latest: LatestCheck,
}

impl MicActivity {
    /// A thread that cannot start counts as a check that failed.
    pub(super) fn start(pids: &[u32]) -> Self {
        let (stop, stopped) = mpsc::channel();
        let activity = Self {
            _stop: stop,
            latest: LatestCheck::default(),
        };
        let pids = pids.to_vec();
        let latest = Arc::clone(&activity.latest);
        let spawned = std::thread::Builder::new()
            .name("mic-activity".into())
            .spawn(move || check_until_stopped(&pids, &latest, &stopped));
        if let Err(error) = spawned {
            *activity.latest.lock().unwrap() =
                Some(Err(format!("cannot start the checks: {error}")));
        }
        activity
    }

    /// The last check completed since the previous call. Never waits for one.
    pub(super) fn latest(&self) -> Option<MicCheck> {
        self.latest.try_lock().ok()?.take()
    }

    /// An activity whose checks the test completes by writing to the slot.
    #[cfg(test)]
    pub(super) fn without_worker() -> (Self, LatestCheck) {
        let latest = LatestCheck::default();
        let activity = Self {
            _stop: mpsc::channel().0,
            latest: Arc::clone(&latest),
        };
        (activity, latest)
    }
}

fn check_until_stopped(pids: &[u32], latest: &LatestCheck, stopped: &Receiver<()>) {
    let com = ComMtaGuard::new();
    loop {
        let check = match &com {
            Ok(_) => find_active_pid_on_default_capture_endpoint(pids),
            Err(error) => Err(error.clone()),
        };
        *latest.lock().unwrap() = Some(check);
        if stopped.recv_timeout(INTERVAL) != Err(RecvTimeoutError::Timeout) {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_never_waits_for_the_session_check() {
        let (activity, latest) = MicActivity::without_worker();
        let mut pending = latest.lock().unwrap();
        assert_eq!(activity.latest(), None);
        *pending = Some(Ok(Some(42)));
        drop(pending);
        assert_eq!(activity.latest(), Some(Ok(Some(42))));
        assert_eq!(activity.latest(), None);
    }
}
