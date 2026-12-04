//! Native recording smoke probe: exercises the real system-mix recording path
//! (the platform recorder chosen by `wiring::recording_ports`) without launching the app, in app-like
//! conditions (level meter callback enabled).
//!
//! Use it to answer "is the bug in the UI or in the native layer?" and to
//! diagnose the macOS TCC pitfall: without the System Audio Recording
//! permission, CoreAudio delivers silence instead of failing. When running
//! from a terminal the TCC permission must be granted to the *terminal app*
//! (System Settings → Privacy & Security → Screen & System Audio Recording),
//! because dev binaries are attributed to it and no prompt is ever shown.
//!
//! Run with audio playing:
//!   cargo run --example record_probe          # records 3s to $TMPDIR
//!   STOP_MS=10000 cargo run --example record_probe
//!   MIC=on cargo run --example record_probe    # also capture the microphone
//!   SESSIONS=8 cargo run --example record_probe  # back-to-back sessions (races)
//!
//! A healthy run prints `result: Ok(())` and a WAV of tens of KB; then check
//! it contains non-silent samples (silence ⇒ TCC permission missing).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use qaptar_core::features::recording::domain::{
    AudioProfile, CaptureMode, MicMode, RecordingControls,
};
use qaptar_core::features::recording::ports::recorder::RecordToWavRequest;

fn env_parse<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn main() {
    let stop_ms: u64 = env_parse("STOP_MS", 3000);
    let sessions: u32 = env_parse("SESSIONS", 1);
    let mic_mode = match std::env::var("MIC").as_deref() {
        Ok("on") => MicMode::On,
        _ => MicMode::Off,
    };
    println!("mic_mode: {mic_mode:?}, sessions: {sessions}, stop_ms: {stop_ms}");

    let recorder = qaptar_core::wiring::recording_ports().recorder;
    for session in 0..sessions {
        let path = std::env::temp_dir().join(format!("qaptar-record-probe-{session}.wav"));

        let meter_count = Arc::new(AtomicUsize::new(0));
        let meter_count_cb = Arc::clone(&meter_count);
        let controls = RecordingControls {
            stop: Arc::new(AtomicBool::new(false)),
            meter_enabled: Arc::new(AtomicBool::new(true)),
            render_gain_amp_bits: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            mic_gain_amp_bits: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            on_level_meter: Some(Arc::new(move |_sample| {
                meter_count_cb.fetch_add(1, Ordering::Relaxed);
            })),
        };

        let stop = Arc::clone(&controls.stop);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(stop_ms));
            stop.store(true, Ordering::Relaxed);
        });

        let started = std::time::Instant::now();
        let result = recorder.record_to_wav(RecordToWavRequest {
            path: &path,
            profile: AudioProfile::Speech,
            mode: CaptureMode::SystemMix,
            resolved_app_pid: None,
            mic_mode,
            render_device_id: None,
            controls: &controls,
        });

        println!(
            "[{session}] result: {result:?} in {:?}, meter events: {}",
            started.elapsed(),
            meter_count.load(Ordering::Relaxed)
        );
        match std::fs::metadata(&path) {
            Ok(m) => println!("[{session}] wav: {} ({} byte)", path.display(), m.len()),
            Err(e) => println!("[{session}] wav non creato: {e}"),
        }
    }
}
