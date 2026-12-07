use crate::recording::domain::LevelMeterSource;
use crate::recording::domain::RecordingControls;

use super::super::diagnostics::MixDiagnostics;
use super::super::meter;
use super::super::sync_controller::PacketSyncStats;
use super::{Recorder, log_mic_sync_offset_established, qpc_to_sample_index};
use crate::recording::infrastructure::windows::capture::wasapi::capture_reader::{
    TimestampedCapturePacket, drain_capture_packets_into_f32,
};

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
        match drain_capture_packets_into_f32(
            &mic_chain.capture,
            mic_chain.in_spec,
            &mut self.mic_packets,
        ) {
            Ok(()) => {}
            Err(_)
                if self
                    .controls
                    .stop
                    .load(std::sync::atomic::Ordering::Relaxed) =>
            {
                return Ok(());
            }
            Err(e) => return Err(e),
        }

        let packets = std::mem::take(&mut self.mic_packets);
        let queued = packets
            .iter()
            .try_for_each(|packet| self.queue_mic_packet(packet, mic_allowed));
        self.mic_packets = packets;
        queued
    }

    /// Converts one mic packet to the master format, reports its level and,
    /// when the mic is allowed, queues it at its place on the render timeline.
    fn queue_mic_packet(
        &mut self,
        packet: &TimestampedCapturePacket,
        mic_allowed: bool,
    ) -> Result<(), String> {
        let packet_index = self.mic_timeline_index(packet.qpc_position_100ns);

        let converter = self
            .mic_chain
            .as_mut()
            .and_then(|mic_chain| mic_chain.converter.as_mut());
        let pushed_slice: &[f32] = match converter {
            Some(converter) => {
                self.mic_converted.clear();
                converter.push(&packet.samples, &mut self.mic_converted)?;
                &self.mic_converted
            }
            None => &packet.samples,
        };

        emit_mic_meter(
            self.controls,
            &mut self.mic_meter,
            self.gains.mic,
            mic_allowed,
            pushed_slice,
        );
        if pushed_slice.is_empty() {
            return Ok(());
        }

        let sync = if mic_allowed {
            self.sync_controller.push_timed_packet(
                &mut self.mic_timeline,
                packet_index,
                pushed_slice,
            )
        } else {
            PacketSyncStats::default()
        };
        count_mic_push(
            &mut self.diagnostics,
            pushed_slice.len(),
            sync,
            self.mic_timeline.available(),
        );
        Ok(())
    }

    /// Where a packet captured at `qpc_position_100ns` falls on the render
    /// timeline. The offset between the two clocks is established once, when
    /// there is enough render timeline context.
    fn mic_timeline_index(&mut self, qpc_position_100ns: u64) -> i64 {
        let raw_packet_index = qpc_to_sample_index(
            qpc_position_100ns,
            self.master_spec.sample_rate_hz,
            self.out_channels,
        );
        if let Some(offset) = self.sync_controller.establish_offset_from_mic(
            self.last_render_sample_index,
            raw_packet_index,
            &mut self.mic_timeline,
        ) {
            log_mic_sync_offset_established(offset);
        }
        self.sync_controller.apply_offset(raw_packet_index)
    }
}

/// Counts one converted mic packet in the window diagnostics; `sync` is empty
/// when the gate kept the packet out of the queue.
fn count_mic_push(
    diagnostics: &mut MixDiagnostics,
    pushed_samples: usize,
    sync: PacketSyncStats,
    queued_samples: usize,
) {
    diagnostics.mic_pushed_samples = diagnostics
        .mic_pushed_samples
        .saturating_add(pushed_samples);
    diagnostics.dropped_samples = diagnostics
        .dropped_samples
        .saturating_add(sync.dropped_samples);
    diagnostics.sync_gap_samples = diagnostics
        .sync_gap_samples
        .saturating_add(sync.gap_samples);
    diagnostics.sync_jitter_absorbed_samples = diagnostics
        .sync_jitter_absorbed_samples
        .saturating_add(sync.jitter_absorbed_samples);
    diagnostics.queue_high_water_samples = diagnostics.queue_high_water_samples.max(queued_samples);
}
