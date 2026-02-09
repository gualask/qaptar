use super::sample_queue::SampleQueue;

#[derive(Debug, Clone, Copy)]
pub struct Gains {
    pub render: f32,
    pub mic: f32,
}

pub fn mix_into(
    out: &mut [f32],
    render: &[f32],
    mic_queue: &mut SampleQueue,
    mic_tmp: &mut Vec<f32>,
    gains: Gains,
    mic_enabled: bool,
) {
    if out.is_empty() {
        return;
    }
    if out.len() != render.len() {
        return;
    }

    out.copy_from_slice(render);

    if !mic_enabled {
        for s in out.iter_mut() {
            *s *= gains.render;
        }
        mic_queue.clear();
        return;
    }

    mic_tmp.clear();
    mic_tmp.resize(out.len(), 0.0);
    let avail = mic_queue.pop_prefix_into(mic_tmp);

    let mut i = 0usize;
    while i < avail {
        out[i] = (out[i] * gains.render) + (mic_tmp[i] * gains.mic);
        i += 1;
    }
    while i < out.len() {
        out[i] *= gains.render;
        i += 1;
    }
}
