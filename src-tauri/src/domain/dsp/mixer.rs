use super::sample_queue::SampleQueue;

#[derive(Debug, Clone, Copy)]
pub struct Gains {
    pub render: f32,
    pub mic: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MixResult {
    pub mic_requested_samples: usize,
    pub mic_mixed_samples: usize,
    pub mic_concealed_samples: usize,
    pub mic_gate_gain_end: f32,
}

pub struct MixMicState<'a> {
    pub mic_queue: &'a mut SampleQueue,
    pub mic_tmp: &'a mut Vec<f32>,
    pub last_mic_frame: &'a mut Vec<f32>,
    pub gains: Gains,
    pub mic_enabled: bool,
    pub channels: usize,
    pub mic_gate_gain: &'a mut f32,
    pub mic_gate_step_per_frame: f32,
}

fn approach(current: f32, target: f32, step: f32) -> f32 {
    if current < target {
        (current + step).min(target)
    } else {
        (current - step).max(target)
    }
}

pub fn mix_into(out: &mut [f32], render: &[f32], state: MixMicState<'_>) -> MixResult {
    let MixMicState {
        mic_queue,
        mic_tmp,
        last_mic_frame,
        gains,
        mic_enabled,
        channels,
        mic_gate_gain,
        mic_gate_step_per_frame,
    } = state;

    if channels == 0 {
        return MixResult::default();
    }
    if out.is_empty() {
        return MixResult {
            mic_gate_gain_end: *mic_gate_gain,
            ..MixResult::default()
        };
    }
    if out.len() != render.len() {
        return MixResult {
            mic_gate_gain_end: *mic_gate_gain,
            ..MixResult::default()
        };
    }
    if !out.len().is_multiple_of(channels) {
        return MixResult {
            mic_gate_gain_end: *mic_gate_gain,
            ..MixResult::default()
        };
    }

    out.copy_from_slice(render);

    let avail = if mic_enabled {
        mic_tmp.clear();
        mic_tmp.resize(out.len(), 0.0);
        mic_queue.pop_prefix_into(mic_tmp)
    } else {
        0
    };

    let step = mic_gate_step_per_frame.max(0.0);
    let mut gate = (*mic_gate_gain).clamp(0.0, 1.0);
    let frames = out.len() / channels;
    let mut mixed = 0usize;
    let mut concealed = 0usize;
    let conceal_decay_per_frame = 0.999f32;
    if last_mic_frame.len() != channels {
        last_mic_frame.clear();
        last_mic_frame.resize(channels, 0.0);
    }

    for frame in 0..frames {
        let frame_base = frame * channels;
        let frame_has_mic = mic_enabled && (frame_base + channels <= avail);
        let target = if frame_has_mic { 1.0 } else { 0.0 };
        gate = approach(gate, target, step);
        for (ch, mic_slot) in last_mic_frame.iter_mut().enumerate().take(channels) {
            let i = frame_base + ch;
            if i < avail {
                let mic = mic_tmp[i];
                *mic_slot = mic;
                out[i] = (out[i] * gains.render) + (mic * gains.mic * gate);
                mixed += 1;
            } else if mic_enabled {
                // Packet-loss concealment for short mic gaps: fade previous sample instead of hard drop.
                let mic = *mic_slot;
                out[i] = (out[i] * gains.render) + (mic * gains.mic * gate);
                *mic_slot *= conceal_decay_per_frame;
                concealed += 1;
            } else {
                out[i] *= gains.render;
                *mic_slot = 0.0;
            }
        }
    }

    *mic_gate_gain = gate;

    if !mic_enabled && gate <= 0.0001 {
        mic_queue.clear();
        for v in last_mic_frame.iter_mut() {
            *v = 0.0;
        }
    }

    MixResult {
        mic_requested_samples: out.len(),
        mic_mixed_samples: mixed,
        mic_concealed_samples: concealed,
        mic_gate_gain_end: gate,
    }
}

pub fn apply_mic_gain_with_gate(
    samples: &mut [f32],
    mic_gain: f32,
    mic_enabled: bool,
    channels: usize,
    mic_gate_gain: &mut f32,
    mic_gate_step_per_frame: f32,
) {
    if channels == 0 || samples.is_empty() || !samples.len().is_multiple_of(channels) {
        return;
    }

    let target = if mic_enabled { 1.0 } else { 0.0 };
    let step = mic_gate_step_per_frame.max(0.0);
    let mut gate = (*mic_gate_gain).clamp(0.0, 1.0);
    let frames = samples.len() / channels;

    for frame in 0..frames {
        gate = approach(gate, target, step);
        let frame_base = frame * channels;
        for ch in 0..channels {
            samples[frame_base + ch] *= mic_gain * gate;
        }
    }

    *mic_gate_gain = gate;
}
