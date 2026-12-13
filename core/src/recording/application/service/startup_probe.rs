use std::sync::{Arc, Mutex};

use crate::recording::application::ports::StartupProbePort;
use crate::recording::domain::MicMode;

/// Reads the device formats while a recording starts.
///
/// Activating a device can block inside an audio driver, so each probe runs on
/// its own thread, and while one is stuck the next ones are skipped.
#[derive(Clone)]
pub(super) struct StartupProbe {
    /// Locked while a probe runs.
    port: Arc<Mutex<Arc<dyn StartupProbePort>>>,
}

impl StartupProbe {
    pub(super) fn new(port: Arc<dyn StartupProbePort>) -> Self {
        Self {
            port: Arc::new(Mutex::new(port)),
        }
    }

    /// Hands the formats to `report`, one line each, or why there are none.
    pub(super) fn run(
        &self,
        mic_mode: MicMode,
        render_device_id: Option<String>,
        report: impl Fn(Vec<String>) + Send + Sync + 'static,
    ) {
        let port = Arc::clone(&self.port);
        let report = Arc::new(report);
        let probe_report = Arc::clone(&report);
        let spawned = std::thread::Builder::new()
            .name("audio-probe".into())
            .spawn(move || {
                probe_report(match port.try_lock() {
                    Ok(port) => port.probe_startup_formats(mic_mode, render_device_id.as_deref()),
                    Err(_) => vec!["audio_probe: skipped: an earlier probe did not finish".into()],
                })
            });
        if let Err(error) = spawned {
            report(vec![format!("audio_probe: error: cannot start: {error}")]);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread::ThreadId;
    use std::time::Duration;

    use super::*;

    const TIMEOUT: Duration = Duration::from_secs(2);

    /// Tells the thread it runs on, then waits to be released.
    struct BlockingProbe {
        entered: mpsc::Sender<ThreadId>,
        release: Mutex<mpsc::Receiver<()>>,
    }

    impl StartupProbePort for BlockingProbe {
        fn probe_startup_formats(&self, _: MicMode, _: Option<&str>) -> Vec<String> {
            self.entered.send(std::thread::current().id()).unwrap();
            self.release.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
            vec!["render_mix_format: 48000 Hz".into()]
        }
    }

    #[test]
    fn a_stuck_probe_blocks_neither_the_caller_nor_the_next_report() {
        let (entered, running) = mpsc::channel();
        let (release, released) = mpsc::channel();
        let probe = StartupProbe::new(Arc::new(BlockingProbe {
            entered,
            release: Mutex::new(released),
        }));
        let run = || {
            let (report, lines) = mpsc::channel();
            probe.run(MicMode::Off, None, move |probed| {
                report.send(probed).unwrap();
            });
            lines
        };

        let stuck = run();
        let probe_thread = running.recv_timeout(TIMEOUT).unwrap();
        assert_ne!(probe_thread, std::thread::current().id());

        let skipped = run().recv_timeout(TIMEOUT).unwrap();
        assert_eq!(
            skipped,
            ["audio_probe: skipped: an earlier probe did not finish"]
        );

        release.send(()).unwrap();
        assert_eq!(
            stuck.recv_timeout(TIMEOUT).unwrap(),
            ["render_mix_format: 48000 Hz"]
        );
    }
}
