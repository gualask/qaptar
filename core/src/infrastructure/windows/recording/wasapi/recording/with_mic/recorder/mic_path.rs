use crate::features::recording::domain::LevelMeterSource;
use crate::features::recording::domain::RecordingControls;

use super::super::meter;
use super::{log_mic_sync_offset_established, qpc_to_sample_index, Recorder};
use crate::infrastructure::windows::recording::wasapi::capture_reader::drain_capture_packets_into_f32;

/// Emits mic meter updates using post-gate mic samples.
fn emit_mic_meter(
    controls: &RecordingControls,
    meter: &mut crate::shared::audio::dsp::Meter,
    mic_gain: f32,
    mic_allowed: bool,
    pushed_slice: &[f32],
) {
    if !controls
        .meter_enabled
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        return;
    }

    let meter_samples = if mic_allowed { pushed_slice } else { &[] };
    let Some(levels) = meter.update_with_gain(meter_samples, mic_gain) else {
        return;
    };

    meter::emit_meter_sample(
        controls,
        LevelMeterSource::Mic,
        levels.ts_ms,
        levels.rms_dbfs,
        levels.peak_dbfs,
    );
}

impl<'a> Recorder<'a> {
    /// Pulls mic packets, aligns them to render timeline and enqueues for mixing.
    pub(super) fn capture_mic_packets(&mut self, mic_allowed: bool) -> Result<(), String> {
        self.mic_packets.clear();
        let Some(mic_chain) = self.mic_chain.as_ref() else {
            return Ok(());
        };
        if let Err(e) = drain_capture_packets_into_f32(
            &mic_chain.capture,
            mic_chain.in_spec,
            &mut self.mic_packets,
        ) {
            if self
                .controls
                .stop
                .load(std::sync::atomic::Ordering::Relaxed)
            {
                return Ok(());
            }
            return Err(e);
        }

        for packet in self.mic_packets.iter() {
            let raw_packet_index = qpc_to_sample_index(
                packet.qpc_position_100ns,
                self.master_spec.sample_rate_hz,
                self.out_channels,
            );
            // Offset is established once when we have enough render timeline context.
            if let Some(offset) = self.sync_controller.establish_offset_from_mic(
                self.last_render_sample_index,
                raw_packet_index,
                &mut self.mic_timeline,
            ) {
                log_mic_sync_offset_established(offset);
            }
            let packet_index = self.sync_controller.apply_offset(raw_packet_index);

            let mut pushed_slice: &[f32] = &packet.samples;
            if let Some(processor) = self
                .mic_chain
                .as_mut()
                .and_then(|mic_chain| mic_chain.processor.as_mut())
            {
                // Optional mic resample/downmix path (profile dependent).
                self.mic_converted.clear();
                processor.push(&packet.samples, &mut self.mic_converted)?;
                pushed_slice = &self.mic_converted;
            }

            if !pushed_slice.is_empty() {
                self.diagnostics.mic_pushed_samples = self
                    .diagnostics
                    .mic_pushed_samples
                    .saturating_add(pushed_slice.len());
                if mic_allowed {
                    let sync = self.sync_controller.push_timed_packet(
                        &mut self.mic_timeline,
                        packet_index,
                        pushed_slice,
                    );
                    self.diagnostics.dropped_samples = self
                        .diagnostics
                        .dropped_samples
                        .saturating_add(sync.dropped_samples);
                    self.diagnostics.sync_gap_samples = self
                        .diagnostics
                        .sync_gap_samples
                        .saturating_add(sync.gap_samples);
                    self.diagnostics.sync_jitter_absorbed_samples = self
                        .diagnostics
                        .sync_jitter_absorbed_samples
                        .saturating_add(sync.jitter_absorbed_samples);
                }
                self.diagnostics.queue_high_water_samples = self
                    .diagnostics
                    .queue_high_water_samples
                    .max(self.mic_timeline.available());
            }

            emit_mic_meter(
                self.controls,
                &mut self.mic_meter,
                self.gains.mic,
                mic_allowed,
                pushed_slice,
            );
        }

        Ok(())
    }
}
