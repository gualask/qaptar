use std::time::{Duration, Instant};

use crate::domain::dsp::mixer::{self, MixResult};
use crate::domain::LevelMeterSource;
use crate::domain::RecordingControls;
use crate::infrastructure::windows::recording::wasapi::capture_reader::drain_capture_packets_into_f32;

use super::super::meter;
use super::{log_mic_sync_offset_established, qpc_to_sample_index, Recorder};

fn emit_output_meter(
    controls: &RecordingControls,
    meter: &mut crate::domain::dsp::Meter,
    render_gain: f32,
    samples: &[f32],
) {
    if !controls
        .meter_enabled
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        return;
    }

    let Some(levels) = meter.update_with_gain(samples, render_gain) else {
        return;
    };

    meter::emit_meter_sample(
        controls,
        LevelMeterSource::Output,
        levels.ts_ms,
        levels.rms_dbfs,
        levels.peak_dbfs,
    );
}

impl<'a> Recorder<'a> {
    pub(super) fn mix_render_packets(
        &mut self,
        render_ready: bool,
        mic_mix_active: bool,
    ) -> Result<bool, String> {
        self.render_packets.clear();
        if !render_ready {
            return Ok(false);
        }

        if let Err(e) = drain_capture_packets_into_f32(
            &self.render_capture,
            self.render_fmt,
            &mut self.render_packets,
        ) {
            if self
                .controls
                .stop
                .load(std::sync::atomic::Ordering::Relaxed)
            {
                return Ok(false);
            }
            return Err(e);
        }

        let mut wrote_audio = false;
        for packet in self.render_packets.iter() {
            if packet.samples.is_empty() {
                continue;
            }
            wrote_audio = true;
            self.last_render_packet_at = Instant::now();
            self.diagnostics.render_samples = self
                .diagnostics
                .render_samples
                .saturating_add(packet.samples.len());
            self.diagnostics.queue_high_water_samples = self
                .diagnostics
                .queue_high_water_samples
                .max(self.mic_queue.available());

            emit_output_meter(
                self.controls,
                &mut self.render_meter,
                self.gains.render,
                &packet.samples,
            );

            let render_sample_index = qpc_to_sample_index(
                packet.qpc_position_100ns,
                self.master_spec.sample_rate_hz,
                self.out_channels,
            );
            self.last_render_sample_index = Some(render_sample_index);
            if let Some(offset) = self
                .sync_controller
                .establish_offset_from_render(render_sample_index, &mut self.mic_queue_start_sample)
            {
                log_mic_sync_offset_established(offset);
            }
            let sync = self.sync_controller.align_queue_to_render(
                &mut self.mic_queue,
                &mut self.mic_queue_start_sample,
                render_sample_index,
                &mut self.mic_queue_scratch,
            );
            self.diagnostics.sync_late_drop_samples = self
                .diagnostics
                .sync_late_drop_samples
                .saturating_add(sync.late_drop_samples);
            self.diagnostics.sync_gap_samples = self
                .diagnostics
                .sync_gap_samples
                .saturating_add(sync.leading_missing_samples);

            self.mixed.clear();
            self.mixed.extend_from_slice(&packet.samples);

            let leading = sync.leading_missing_samples.min(self.mixed.len());
            if leading > 0 {
                for s in self.mixed.iter_mut().take(leading) {
                    *s *= self.gains.render;
                }
                self.gate_step_scratch.clear();
                self.gate_step_scratch.resize(leading, 0.0);
                mixer::apply_mic_gain_with_gate(
                    &mut self.gate_step_scratch,
                    self.gains.mic,
                    false,
                    self.out_channels,
                    &mut self.mic_gate_mix_gain,
                    self.mic_gate_step_per_frame,
                );
            }

            let mut tail_mix_result = MixResult::default();
            if leading < self.mixed.len() {
                tail_mix_result = mixer::mix_into(
                    &mut self.mixed[leading..],
                    &packet.samples[leading..],
                    mixer::MixMicState {
                        mic_queue: &mut self.mic_queue,
                        mic_tmp: &mut self.mic_tmp,
                        last_mic_frame: &mut self.last_mic_frame,
                        gains: self.gains,
                        mic_enabled: mic_mix_active,
                        channels: self.out_channels,
                        mic_gate_gain: &mut self.mic_gate_mix_gain,
                        mic_gate_step_per_frame: self.mic_gate_step_per_frame,
                    },
                );
                if tail_mix_result.mic_mixed_samples > 0 {
                    self.mic_queue_start_sample = self.mic_queue_start_sample.map(|start| {
                        start.saturating_add(tail_mix_result.mic_mixed_samples as i64)
                    });
                }
            }

            if self.mic_queue.available() == 0 {
                self.mic_queue_start_sample = None;
            }

            self.diagnostics.concealed_samples = self
                .diagnostics
                .concealed_samples
                .saturating_add(tail_mix_result.mic_concealed_samples);
            let tail_underflow = tail_mix_result
                .mic_requested_samples
                .saturating_sub(tail_mix_result.mic_mixed_samples);
            let total_underflow = leading.saturating_add(tail_underflow);
            if mic_mix_active || tail_mix_result.mic_gate_gain_end > 0.0001 {
                self.diagnostics.underflow_samples = self
                    .diagnostics
                    .underflow_samples
                    .saturating_add(total_underflow);
            }
            self.diagnostics.queue_high_water_samples = self
                .diagnostics
                .queue_high_water_samples
                .max(self.mic_queue.available());

            self.pipeline.push_interleaved_f32(&self.mixed)?;
        }

        Ok(wrote_audio)
    }

    pub(super) fn flush_mic_only_chunks(&mut self, mic_mix_active: bool) -> Result<(), String> {
        if !mic_mix_active || self.last_render_packet_at.elapsed() < Duration::from_millis(40) {
            return Ok(());
        }

        while self.mic_queue.available() >= self.mic_only_chunk_samples {
            self.mixed.clear();
            self.mixed.resize(self.mic_only_chunk_samples, 0.0);
            let popped = self.mic_queue.pop_prefix_into(&mut self.mixed);
            if popped == 0 {
                break;
            }
            if let Some(start) = self.mic_queue_start_sample {
                self.mic_queue_start_sample = Some(start.saturating_add(popped as i64));
            }
            if self.mic_queue.available() == 0 {
                self.mic_queue_start_sample = None;
            }
            let written = popped / self.out_channels * self.out_channels;
            if written == 0 {
                break;
            }
            mixer::apply_mic_gain_with_gate(
                &mut self.mixed[..written],
                self.gains.mic,
                true,
                self.out_channels,
                &mut self.mic_gate_mix_gain,
                self.mic_gate_step_per_frame,
            );
            self.diagnostics.queue_high_water_samples = self
                .diagnostics
                .queue_high_water_samples
                .max(self.mic_queue.available());
            self.pipeline.push_interleaved_f32(&self.mixed[..written])?;
        }
        Ok(())
    }
}
