use std::time::{Duration, Instant};

use crate::domain::MicMode;

pub(super) fn mic_allowed(
    mic_mode: MicMode,
    mic_gate_pids: Option<&[u32]>,
    mic_gate_state: &mut bool,
    last_gate_check: &mut Instant,
    gate_interval: Duration,
) -> bool {
    match mic_mode {
        MicMode::On => true,
        MicMode::Auto => {
            let pids = mic_gate_pids.unwrap_or(&[]);
            if pids.is_empty() {
                true
            } else if last_gate_check.elapsed() >= gate_interval {
                *last_gate_check = Instant::now();
                *mic_gate_state =
                    crate::infrastructure::windows::mic_gating::is_any_pid_active_on_default_capture_endpoint(pids)
                        .unwrap_or(true);
                *mic_gate_state
            } else {
                *mic_gate_state
            }
        }
        MicMode::Off => false,
    }
}
