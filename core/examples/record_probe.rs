//! Exercise the real recorder, including app selection and the service's
//! cancellable wait. Run with audio playing. A WAV full of silence can mean
//! the terminal lacks System Audio Recording permission on macOS.
//!
//!   cargo run --locked -p qaptar-core --example record_probe
//!   LIST_APPS=playing cargo run --locked -p qaptar-core --example record_probe
//!   APP="Google Chrome" MIC=auto STOP_MS=10000 cargo run --locked -p qaptar-core --example record_probe
//!   MIC=on SESSIONS=8 cargo run --locked -p qaptar-core --example record_probe

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use qaptar_core::recording::domain::{
    AppEntry, AppSelector, AudioProfile, CaptureMode, MicMode, STOP_TIMEOUT,
};
use qaptar_core::recording::{RecordingOutcome, StartRecordingRequest};

fn env_parse<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn app_path(entry: &AppEntry) -> Option<&str> {
    match &entry.selector {
        AppSelector::ByExePath { exe_path } => Some(exe_path),
        AppSelector::ByName { .. } => None,
    }
}

fn select_app(apps: Vec<AppEntry>, requested: &str) -> Result<AppSelector, String> {
    let mut matching = apps
        .into_iter()
        .filter(|entry| entry.display == requested || app_path(entry) == Some(requested));
    let first = matching
        .next()
        .ok_or_else(|| format!("no app named {requested:?}"))?;
    if matching.next().is_some() {
        return Err(format!(
            "ambiguous APP={requested:?}. Set APP to the exact executable path shown by LIST_APPS=all"
        ));
    }
    Ok(first.selector)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (recorder, system, _) = qaptar_core::wiring::build_app_services(None, None);
    if let Ok(filter) = std::env::var("LIST_APPS") {
        for entry in system.list_apps(filter == "playing", None)? {
            println!(
                "{} {:?}\t{}",
                entry.display,
                entry.pids,
                app_path(&entry).unwrap_or_default()
            );
        }
        return Ok(());
    }

    let mode = match std::env::var("APP") {
        Ok(name) => CaptureMode::App {
            selected_app: Some(select_app(system.list_apps(false, None)?, &name)?),
        },
        Err(std::env::VarError::NotPresent) => CaptureMode::SystemMix,
        Err(error) => return Err(error.into()),
    };
    let stop_after = Duration::from_millis(env_parse("STOP_MS", 3000));
    let sessions: u32 = env_parse("SESSIONS", 1);
    let mic_mode = match std::env::var("MIC").as_deref() {
        Ok("on") => MicMode::On,
        Ok("auto") => MicMode::Auto,
        _ => MicMode::Off,
    };
    recorder.set_debug_log_enabled(std::env::var_os("DEBUG_LOG").is_some());
    recorder.set_meter_enabled(true);
    println!("mode: {mode:?}, mic: {mic_mode:?}, sessions: {sessions}, stop after: {stop_after:?}");
    for session in 0..sessions {
        let meter = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&meter);
        let (sender, finished) = mpsc::channel();
        let started = Instant::now();
        recorder.start(StartRecordingRequest {
            profile: AudioProfile::Speech,
            mode: mode.clone(),
            mic_mode,
            output_dir: Some(std::env::temp_dir()),
            render_device_id: None,
            on_prepared: None,
            on_started: Some(Arc::new(move |_| {
                println!("[{session}] started after {:?}", started.elapsed())
            })),
            on_finished: Some(Arc::new(move |outcome| {
                let _ = sender.send(outcome);
            })),
            on_force_stopped: None,
            on_level_meter: Some(Arc::new(move |_| {
                count.fetch_add(1, Ordering::Relaxed);
            })),
        })?;
        let outcome = match finished.recv_timeout(stop_after) {
            Ok(outcome) => outcome,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                recorder.stop()?;
                finished.recv_timeout(STOP_TIMEOUT + Duration::from_secs(1))?
            }
            Err(error) => return Err(error.into()),
        };
        println!(
            "[{session}] {outcome:?} in {:?}, meter events: {}",
            started.elapsed(),
            meter.load(Ordering::Relaxed)
        );
        match outcome {
            RecordingOutcome::Saved { path } => {
                println!(
                    "[{session}] wav: {path} ({} bytes)",
                    std::fs::metadata(&path)?.len()
                );
            }
            RecordingOutcome::StoppedBeforeCapture => {}
            RecordingOutcome::Failed { failure, .. } => return Err(format!("{failure:?}").into()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use qaptar_core::recording::domain::{ProcessInfo, app_entries};

    #[test]
    fn duplicate_names_require_the_exact_executable_path() {
        let player = |pid, path: &str| ProcessInfo {
            pid,
            parent_pid: 0,
            name: "Player".into(),
            exe_path: Some(path.into()),
        };
        let first = player(1, "/Applications/Player");
        let second = player(2, "/Other/Player");
        let apps = app_entries(&[first, second.clone()]);
        assert!(
            select_app(apps.clone(), "Player")
                .unwrap_err()
                .contains("ambiguous")
        );
        assert!(select_app(apps.clone(), "/missing/Player").is_err());
        let expected = AppSelector::from_process(&second);
        assert_eq!(select_app(apps, "/Other/Player").unwrap(), expected);
        assert_eq!(
            select_app(app_entries(&[second]), "Player").unwrap(),
            expected
        );
    }
}
