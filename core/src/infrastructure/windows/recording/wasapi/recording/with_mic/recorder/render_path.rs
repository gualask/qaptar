use std::time::{Duration, Instant};

use crate::features::recording::domain::LevelMeterSource;
use crate::features::recording::domain::RecordingControls;
use crate::infrastructure::windows::recording::wasapi::capture_reader::{
    drain_capture_packets_into_f32, TimestampedCapturePacket,
};
use crate::shared::audio::dsp::mixer::{self, MixResult};

use super::super::meter;
use super::super::sync_controller::AlignSyncStats;
use super::{log_mic_sync_offset_established, qpc_to_sample_index, Recorder};

/// Emits output meter updates using post-gain render samples.
fn emit_output_meter(
    controls: &RecordingControls,
    meter: &mut crate::shared::audio::dsp::Meter,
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
    /// Mixes render packets with synchronized mic queue content.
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
        let mut packets = std::mem::take(&mut self.render_packets);
        for packet in packets.iter() {
            if packet.samples.is_empty() {
                continue;
            }
            wrote_audio = true;
            self.process_render_packet(packet, mic_mix_active)?;
        }
        packets.clear();
        self.render_packets = packets;

        Ok(wrote_audio)
    }

    /// Flushes mic-only chunks when render is temporarily absent.
    pub(super) fn flush_mic_only_chunks(&mut self, mic_mix_active: bool) -> Result<(), String> {
        if !mic_mix_active || self.last_render_packet_at.elapsed() < Duration::from_millis(40) {
            return Ok(());
        }

        while self.mic_timeline.available() >= self.mic_only_chunk_samples {
            self.mixed.clear();
            self.mixed.resize(self.mic_only_chunk_samples, 0.0);
            let popped = self.mic_timeline.pop_prefix_into(&mut self.mixed);
            if popped == 0 {
                break;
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
                .max(self.mic_timeline.available());
            self.pipeline.push_interleaved_f32(&self.mixed[..written])?;
        }
        Ok(())
    }

    /// Processes one render packet end-to-end: sync, mix, diagnostics, pipeline push.
    /// Processes one render packet end-to-end and pushes it to the pipeline.
    fn process_render_packet(
        &mut self,
        packet: &TimestampedCapturePacket,
        mic_mix_active: bool,
    ) -> Result<(), String> {
        const SILENT_EPSILON: f32 = 1e-6;

        self.last_render_packet_at = Instant::now();
        self.diagnostics.render_samples = self
            .diagnostics
            .render_samples
            .saturating_add(packet.samples.len());
        self.total_render_samples = self
            .total_render_samples
            .saturating_add(packet.samples.len());
        let packet_peak_abs = packet
            .samples
            .iter()
            .map(|v| v.abs())
            .fold(0.0f32, f32::max);
        self.diagnostics.render_peak_abs_max =
            self.diagnostics.render_peak_abs_max.max(packet_peak_abs);
        let packet_non_silent = packet
            .samples
            .iter()
            .filter(|v| v.abs() > SILENT_EPSILON)
            .count();
        self.diagnostics.render_non_silent_samples = self
            .diagnostics
            .render_non_silent_samples
            .saturating_add(packet_non_silent);
        self.total_render_non_silent_samples = self
            .total_render_non_silent_samples
            .saturating_add(packet_non_silent);
        self.diagnostics.queue_high_water_samples = self
            .diagnostics
            .queue_high_water_samples
            .max(self.mic_timeline.available());

        emit_output_meter(
            self.controls,
            &mut self.render_meter,
            self.gains.render,
            &packet.samples,
        );

        let sync = self.update_render_alignment(packet);
        let (leading, tail_mix_result) = self.mix_packet_into_output(packet, sync, mic_mix_active);
        self.update_post_mix_diagnostics(tail_mix_result, leading, mic_mix_active);

        self.pipeline.push_interleaved_f32(&self.mixed)?;
        Ok(())
    }

    /// Aligns mic timeline to the current render packet timestamp.
    /// Updates render/mic timeline alignment for this render packet.
    fn update_render_alignment(&mut self, packet: &TimestampedCapturePacket) -> AlignSyncStats {
        let render_sample_index = qpc_to_sample_index(
            packet.qpc_position_100ns,
            self.master_spec.sample_rate_hz,
            self.out_channels,
        );
        self.last_render_sample_index = Some(render_sample_index);
        // Establish initial offset when render timeline becomes available first.
        if let Some(offset) = self
            .sync_controller
            .establish_offset_from_render(render_sample_index, &mut self.mic_timeline)
        {
            log_mic_sync_offset_established(offset);
        }
        // Align mic queue start to current render packet position.
        let sync = self
            .sync_controller
            .align_queue_to_render(&mut self.mic_timeline, render_sample_index);
        self.diagnostics.sync_late_drop_samples = self
            .diagnostics
            .sync_late_drop_samples
            .saturating_add(sync.late_drop_samples);
        self.diagnostics.sync_gap_samples = self
            .diagnostics
            .sync_gap_samples
            .saturating_add(sync.leading_missing_samples);
        sync
    }

    /// Mixes one render packet with available mic data and returns mix stats.
    /// Mixes one render packet with queued mic data and returns mix stats.
    fn mix_packet_into_output(
        &mut self,
        packet: &TimestampedCapturePacket,
        sync: AlignSyncStats,
        mic_mix_active: bool,
    ) -> (usize, MixResult) {
        self.mixed.clear();
        self.mixed.extend_from_slice(&packet.samples);

        let leading = sync.leading_missing_samples.min(self.mixed.len());
        if leading > 0 {
            // If mic starts later than render, keep early render-only segment.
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
            // Tail region has both render and potential mic content.
            tail_mix_result = mixer::mix_into(
                &mut self.mixed[leading..],
                &packet.samples[leading..],
                mixer::MixMicState {
                    mic_queue: self.mic_timeline.queue_mut(),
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
                self.mic_timeline
                    .advance_start_by_samples(tail_mix_result.mic_mixed_samples);
            }
        }

        (leading, tail_mix_result)
    }

    /// Updates underflow/concealment diagnostics after packet mix.
    /// Updates underflow/concealment/high-water diagnostics after packet mix.
    fn update_post_mix_diagnostics(
        &mut self,
        tail_mix_result: MixResult,
        leading: usize,
        mic_mix_active: bool,
    ) {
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
            .max(self.mic_timeline.available());
    }
}
