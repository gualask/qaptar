use std::time::{Duration, Instant};

use crate::recording::domain::MicMode;

pub(super) fn mic_allowed(
    mic_mode: MicMode,
    mic_gate_pids: Option<&[u32]>,
    mic_gate_state: &mut bool,
    last_gate_check: &mut Instant,
    gate_interval: Duration,
) -> (bool, Option<u32>) {
    match mic_mode {
        MicMode::On => (true, None),
        MicMode::Auto => {
            let pids = mic_gate_pids.unwrap_or(&[]);
            if pids.is_empty() {
                (true, None)
            } else if last_gate_check.elapsed() >= gate_interval {
                *last_gate_check = Instant::now();
                match crate::recording::infrastructure::windows::audio_sessions::find_active_pid_on_default_capture_endpoint(pids) {
                    Ok(Some(matched_pid)) => {
                        *mic_gate_state = true;
                        (true, Some(matched_pid))
                    }
                    Ok(None) => {
                        *mic_gate_state = false;
                        (false, None)
                    }
                    Err(_) => {
                        // Fail-open to avoid losing local mic when session probing fails.
                        *mic_gate_state = true;
                        (true, None)
                    }
                }
            } else {
                (*mic_gate_state, None)
            }
        }
        MicMode::Off => (false, None),
    }
}
