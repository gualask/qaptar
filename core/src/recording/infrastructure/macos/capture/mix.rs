use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use cpal::traits::StreamTrait;

use crate::recording::domain::RecordingControls;
use crate::shared::audio::AudioSpec;
use crate::shared::audio::dsp::{SampleQueue, mixer};

use super::super::capture_ring::CaptureReader;
use super::super::microphone::MicCapture;
use super::COMPONENT;

/// After this long without system audio, the microphone is written on its own.
const RENDER_SILENCE: Duration = Duration::from_millis(100);
const MIC_QUEUE_SECONDS: usize = 5;

/// What the mix carries from one block to the next: the system audio block
/// being written, the microphone and its queue, and the gate between them.
pub(super) struct Mix {
    channels: usize,
    pub(super) mic: Option<MicCapture>,
    mic_enabled: bool,
    mic_queue: SampleQueue,
    mic_tmp: Vec<f32>,
    last_mic_frame: Vec<f32>,
    mic_gate_gain: f32,
    mic_gate_step_per_frame: f32,
    render_block: Vec<f32>,
    mixed: Vec<f32>,
    last_render: Instant,
}

impl Mix {
    pub(super) fn new(spec: AudioSpec, mic: Option<MicCapture>) -> Self {
        let channels = usize::from(spec.channels);
        let max_mic_samples = MIC_QUEUE_SECONDS
            .saturating_mul(spec.sample_rate_hz as usize)
            .saturating_mul(channels);
        Self {
            channels,
            mic_enabled: mic.is_some(),
            mic,
            mic_queue: SampleQueue::new(max_mic_samples),
            mic_tmp: Vec::new(),
            last_mic_frame: vec![0.0; channels],
            mic_gate_gain: 0.0,
            mic_gate_step_per_frame: 1.0 / ((spec.sample_rate_hz as f32 * 8.0) / 1000.0).max(1.0),
            render_block: Vec::new(),
            mixed: Vec::new(),
            last_render: Instant::now(),
        }
    }

    pub(super) fn set_mic_enabled(&mut self, enabled: bool) {
        if enabled != self.mic_enabled {
            self.mic_enabled = enabled;
            self.mic_queue.clear();
            self.mic_gate_gain = 0.0;
            self.last_mic_frame.fill(0.0);
            if let Some(mic) = &mut self.mic {
                mic.reader.clear();
            }
            crate::recording::application::DEBUG_LOG.event(
                "debug",
                COMPONENT,
                "mic_gate_state_changed",
                &[("enabled", &enabled.to_string())],
            );
        }
    }

    pub(super) fn play_mic(&self) -> Result<(), String> {
        let Some(mic) = self.mic.as_ref() else {
            return Ok(());
        };
        mic.stream
            .play()
            .map_err(|e| format!("macOS microphone stream play failed: {e}"))
    }

    /// Called once both streams play: drops the microphone audio captured so
    /// far and counts the render silence from now.
    pub(super) fn discard_mic_head(&mut self) {
        if let Some(mic) = self.mic.as_mut() {
            mic.reader.clear();
        }
        self.last_render = Instant::now();
    }

    /// Reads the next block of system audio. The tap goes quiet when no
    /// process is rendering audio, so a mic-only session would otherwise
    /// never write anything: after `RENDER_SILENCE` the block is silence sized
    /// to the queued mic audio, and the mic capture rate paces the writes.
    /// `false` when there is nothing to write yet.
    pub(super) fn next_render_block(
        &mut self,
        system: &mut CaptureReader,
        controls: &RecordingControls,
    ) -> Result<bool, String> {
        if system.read_into(&mut self.render_block) == 0 {
            self.drain_mic(controls)?;
            let mic_samples = self.mic_queue.available() / self.channels * self.channels;
            if self.mic.is_none() || mic_samples == 0 || self.last_render.elapsed() < RENDER_SILENCE
            {
                return Ok(false);
            }
            self.render_block.resize(mic_samples, 0.0);
        }
        self.last_render = Instant::now();
        Ok(true)
    }

    pub(super) fn drain_mic(&mut self, controls: &RecordingControls) -> Result<(), String> {
        match self.mic.as_mut() {
            Some(mic) => mic.drain_into(
                &mut self.mic_queue,
                self.channels,
                self.mic_enabled,
                controls,
            ),
            None => Ok(()),
        }
    }

    /// The render block mixed with the queued microphone audio.
    pub(super) fn mix(&mut self, controls: &RecordingControls) -> &[f32] {
        let render_gain = f32::from_bits(controls.render_gain_amp_bits.load(Ordering::Relaxed));
        let mic_gain = f32::from_bits(controls.mic_gain_amp_bits.load(Ordering::Relaxed));
        self.mixed.clear();
        self.mixed.resize(self.render_block.len(), 0.0);
        mixer::mix_into(
            &mut self.mixed,
            &self.render_block,
            mixer::MixMicState {
                mic_queue: &mut self.mic_queue,
                mic_tmp: &mut self.mic_tmp,
                last_mic_frame: &mut self.last_mic_frame,
                gains: mixer::Gains {
                    render: render_gain,
                    mic: mic_gain,
                },
                mic_enabled: self.mic_enabled,
                channels: self.channels,
                mic_gate_gain: &mut self.mic_gate_gain,
                mic_gate_step_per_frame: self.mic_gate_step_per_frame,
            },
        );
        &self.mixed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::audio::SampleFormat;

    #[test]
    fn closing_auto_mic_discards_buffered_speech_and_concealment_history() {
        let mut mix = Mix::new(AudioSpec::new(48000, 2, SampleFormat::Float32), None);
        mix.set_mic_enabled(true);
        mix.mic_queue.push_slice(&[0.3, 0.4]);
        mix.last_mic_frame.fill(0.4);
        mix.mic_gate_gain = 1.0;
        mix.set_mic_enabled(false);
        mix.set_mic_enabled(true);
        assert_eq!(mix.mic_queue.available(), 0);
        assert_eq!(mix.last_mic_frame, [0.0, 0.0]);
        assert_eq!(mix.mic_gate_gain, 0.0);
    }
}
