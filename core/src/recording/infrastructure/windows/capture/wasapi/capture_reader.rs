use windows::Win32::Media::Audio::{AUDCLNT_BUFFERFLAGS_SILENT, IAudioCaptureClient};

use super::format::{CaptureFormat, CaptureSampleFormat};

pub(crate) struct TimestampedCapturePacket {
    pub(crate) qpc_position_100ns: u64,
    pub(crate) samples: Vec<f32>,
}

/// Appends the samples of every waiting packet to `out`.
pub(crate) fn drain_capture_into_f32(
    capture_client: &IAudioCaptureClient,
    in_spec: CaptureFormat,
    out: &mut Vec<f32>,
) -> Result<(), String> {
    for_each_packet(capture_client, |packet| packet.append_samples(in_spec, out))
}

/// Appends every waiting packet to `out`, with the time it was captured at.
pub(crate) fn drain_capture_packets_into_f32(
    capture_client: &IAudioCaptureClient,
    in_spec: CaptureFormat,
    out: &mut Vec<TimestampedCapturePacket>,
) -> Result<(), String> {
    for_each_packet(capture_client, |packet| {
        let mut samples = Vec::with_capacity(packet.sample_count(in_spec));
        packet.append_samples(in_spec, &mut samples)?;
        out.push(TimestampedCapturePacket {
            qpc_position_100ns: packet.qpc_position_100ns,
            samples,
        });
        Ok(())
    })
}

/// Hands every waiting packet to `read`, then gives it back to WASAPI, even
/// one that could not be read: the client gets no other packet until then.
fn for_each_packet(
    capture_client: &IAudioCaptureClient,
    mut read: impl FnMut(&LentPacket) -> Result<(), String>,
) -> Result<(), String> {
    while unsafe { capture_client.GetNextPacketSize() }
        .map_err(|e| format!("IAudioCaptureClient.GetNextPacketSize failed: {e:?}"))?
        != 0
    {
        let packet = LentPacket::next(capture_client)?;
        if packet.frames == 0 {
            break;
        }
        let read = read(&packet);
        let released = unsafe { capture_client.ReleaseBuffer(packet.frames) };
        read?;
        released.map_err(|e| format!("IAudioCaptureClient.ReleaseBuffer failed: {e:?}"))?;
    }
    Ok(())
}

/// A packet in WASAPI's own buffer, valid until it is released.
struct LentPacket {
    data: *mut u8,
    frames: u32,
    flags: u32,
    qpc_position_100ns: u64,
}

impl LentPacket {
    fn next(capture_client: &IAudioCaptureClient) -> Result<Self, String> {
        let mut packet = Self {
            data: std::ptr::null_mut(),
            frames: 0,
            flags: 0,
            qpc_position_100ns: 0,
        };
        unsafe {
            capture_client.GetBuffer(
                &mut packet.data,
                &mut packet.frames,
                &mut packet.flags,
                None,
                Some(&mut packet.qpc_position_100ns),
            )
        }
        .map_err(|e| format!("IAudioCaptureClient.GetBuffer failed: {e:?}"))?;
        Ok(packet)
    }

    fn sample_count(&self, in_spec: CaptureFormat) -> usize {
        self.frames as usize * usize::from(in_spec.channels)
    }

    fn append_samples(&self, in_spec: CaptureFormat, out: &mut Vec<f32>) -> Result<(), String> {
        let samples = self.sample_count(in_spec);
        if self.flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
            out.extend(std::iter::repeat_n(0.0, samples));
            return Ok(());
        }
        if self.data.is_null() {
            return Err("IAudioCaptureClient.GetBuffer returned null data".to_string());
        }
        // SAFETY: the packet holds `frames` frames in the stream's format, and
        // `self` is only read before the packet is released.
        let bytes = unsafe {
            std::slice::from_raw_parts(self.data, samples * in_spec.sample_format.byte_width())
        };
        append_decoded(in_spec.sample_format, bytes, out);
        Ok(())
    }
}

/// Appends little-endian samples to `out`, full scale at 1. Integer samples
/// are left aligned: each is read at the scale of its whole container.
fn append_decoded(format: CaptureSampleFormat, bytes: &[u8], out: &mut Vec<f32>) {
    const I16_FULL_SCALE: f32 = 32_768.0;
    const I32_FULL_SCALE: f32 = 2_147_483_648.0;
    match format {
        CaptureSampleFormat::Float32 => {
            out.extend(bytes.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)));
        }
        CaptureSampleFormat::Pcm16 => {
            let samples = bytes.as_chunks().0.iter().map(|b| i16::from_le_bytes(*b));
            out.extend(samples.map(|v| v as f32 / I16_FULL_SCALE));
        }
        CaptureSampleFormat::Pcm24 => {
            let samples = bytes.as_chunks().0.iter();
            let samples = samples.map(|&[lo, mid, hi]| i32::from_le_bytes([0, lo, mid, hi]));
            out.extend(samples.map(|v| v as f32 / I32_FULL_SCALE));
        }
        CaptureSampleFormat::Pcm32 => {
            let samples = bytes.as_chunks().0.iter().map(|b| i32::from_le_bytes(*b));
            out.extend(samples.map(|v| v as f32 / I32_FULL_SCALE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decoded(format: CaptureSampleFormat, bytes: &[u8]) -> Vec<f32> {
        let mut out = Vec::new();
        append_decoded(format, bytes, &mut out);
        out
    }

    #[test]
    fn every_format_keeps_sign_and_level() {
        use CaptureSampleFormat::{Float32, Pcm16, Pcm24, Pcm32};

        assert_eq!(decoded(Pcm16, &[0, 0x40, 0, 0xc0]), [0.5, -0.5]);
        assert_eq!(decoded(Pcm24, &[0, 0, 0x40, 0, 0, 0xc0]), [0.5, -0.5]);
        assert_eq!(decoded(Pcm32, &[0, 0, 0, 0x40, 0, 0, 0, 0xc0]), [0.5, -0.5]);
        let floats = [0.25f32, -1.5].map(f32::to_le_bytes);
        assert_eq!(decoded(Float32, floats.as_flattened()), [0.25, -1.5]);
    }

    #[test]
    fn a_packet_is_read_wherever_it_starts_in_memory() {
        let in_spec = CaptureFormat {
            sample_rate_hz: 48000,
            channels: 2,
            sample_format: CaptureSampleFormat::Pcm32,
            valid_bits_per_sample: 24,
        };
        let mut data = [0u8, 0, 0, 0, 0x40, 0, 0, 0, 0xc0];
        let start = data[1..].as_mut_ptr();
        let packet = |flags| LentPacket {
            data: start,
            frames: 1,
            flags,
            qpc_position_100ns: 0,
        };
        let mut out = Vec::new();
        packet(0).append_samples(in_spec, &mut out).unwrap();
        packet(AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)
            .append_samples(in_spec, &mut out)
            .unwrap();
        assert_eq!(out, [0.5, -0.5, 0.0, 0.0]);
    }
}
