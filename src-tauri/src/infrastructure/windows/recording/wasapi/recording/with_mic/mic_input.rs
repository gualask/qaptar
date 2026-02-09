use std::time::{Duration, Instant};

use crate::domain::dsp::{F32Processor, Meter, SampleQueue};
use crate::domain::{MicMode, RecordingControls};

use super::super::super::capture_reader::drain_capture_into_f32;

pub(super) enum TickControl {
    Continue {
        any: bool,
        mic_pushed_samples: usize,
    },
    Break,
}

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

pub(super) struct MicTick<'a> {
    pub(super) mic_capture: Option<&'a windows::Win32::Media::Audio::IAudioCaptureClient>,
    pub(super) mic_in_spec: Option<super::super::super::format::CaptureFormat>,
    pub(super) mic_processor: &'a mut Option<F32Processor>,
    pub(super) mic_queue: &'a mut SampleQueue,
    pub(super) mic_buf: &'a mut Vec<f32>,
    pub(super) mic_converted: &'a mut Vec<f32>,
    pub(super) mic_meter: &'a mut Meter,
    pub(super) controls: &'a RecordingControls,
    pub(super) gains_mic: f32,
    pub(super) mic_allowed: bool,
}

pub(super) fn tick_mic(ctx: MicTick<'_>) -> Result<TickControl, String> {
    let (Some(mic_capture), Some(mic_in_spec)) = (ctx.mic_capture, ctx.mic_in_spec) else {
        return Ok(TickControl::Continue {
            any: false,
            mic_pushed_samples: 0,
        });
    };

    ctx.mic_buf.clear();
    if let Err(e) = drain_capture_into_f32(mic_capture, mic_in_spec, ctx.mic_buf) {
        if ctx.controls.stop.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(TickControl::Break);
        }
        return Err(e);
    }

    let mut any = false;
    let mut mic_pushed_samples = 0usize;

    if !ctx.mic_buf.is_empty() {
        any = true;
        if ctx.mic_allowed {
            if let Some(proc) = ctx.mic_processor.as_mut() {
                ctx.mic_converted.clear();
                proc.push(ctx.mic_buf, ctx.mic_converted)?;
                mic_pushed_samples = ctx.mic_converted.len();
                ctx.mic_queue.push_slice(ctx.mic_converted);
            } else {
                mic_pushed_samples = ctx.mic_buf.len();
                ctx.mic_queue.push_slice(ctx.mic_buf);
            }
        }
    }

    if ctx
        .controls
        .meter_enabled
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        let meter_samples: &[f32] = if !ctx.mic_allowed {
            &[]
        } else if ctx.mic_processor.is_some() {
            ctx.mic_converted
        } else {
            ctx.mic_buf
        };
        if let Some(levels) = ctx.mic_meter.update_with_gain(meter_samples, ctx.gains_mic) {
            super::meter::emit_meter_sample(
                ctx.controls,
                crate::domain::LevelMeterSource::Mic,
                levels.ts_ms,
                levels.rms_dbfs,
                levels.peak_dbfs,
            );
        }
    }

    Ok(TickControl::Continue {
        any,
        mic_pushed_samples,
    })
}
