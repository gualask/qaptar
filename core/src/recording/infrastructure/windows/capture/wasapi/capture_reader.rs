use super::format::{CaptureFormat, CaptureSampleFormat};

#[cfg(windows)]
pub(crate) struct TimestampedCapturePacket {
    pub(crate) qpc_position_100ns: u64,
    pub(crate) samples: Vec<f32>,
}

#[cfg(windows)]
pub(crate) fn drain_capture_into_f32(
    capture_client: &windows::Win32::Media::Audio::IAudioCaptureClient,
    in_spec: CaptureFormat,
    out: &mut Vec<f32>,
) -> Result<(), String> {
    let channels = in_spec.channels as usize;
    if channels == 0 {
        return Err("invalid channel count".to_string());
    }

    while {
        let packet_frames: u32 = unsafe { capture_client.GetNextPacketSize() }
            .map_err(|e| format!("IAudioCaptureClient.GetNextPacketSize failed: {e:?}"))?;
        packet_frames != 0
    } {
        let mut data_ptr: *mut u8 = std::ptr::null_mut();
        let mut frames: u32 = 0;
        let mut flags: u32 = 0;
        unsafe {
            capture_client
                .GetBuffer(&mut data_ptr, &mut frames, &mut flags, None, None)
                .map_err(|e| format!("IAudioCaptureClient.GetBuffer failed: {e:?}"))?;
        }

        if frames == 0 {
            unsafe { capture_client.ReleaseBuffer(frames) }
                .map_err(|e| format!("IAudioCaptureClient.ReleaseBuffer failed: {e:?}"))?;
            break;
        }

        append_packet_samples_to_f32(in_spec, channels, data_ptr, frames, flags, out)?;

        unsafe { capture_client.ReleaseBuffer(frames) }
            .map_err(|e| format!("IAudioCaptureClient.ReleaseBuffer failed: {e:?}"))?;
    }

    Ok(())
}

#[cfg(windows)]
pub(crate) fn drain_capture_packets_into_f32(
    capture_client: &windows::Win32::Media::Audio::IAudioCaptureClient,
    in_spec: CaptureFormat,
    out: &mut Vec<TimestampedCapturePacket>,
) -> Result<(), String> {
    let channels = in_spec.channels as usize;
    if channels == 0 {
        return Err("invalid channel count".to_string());
    }

    while {
        let packet_frames: u32 = unsafe { capture_client.GetNextPacketSize() }
            .map_err(|e| format!("IAudioCaptureClient.GetNextPacketSize failed: {e:?}"))?;
        packet_frames != 0
    } {
        let mut data_ptr: *mut u8 = std::ptr::null_mut();
        let mut frames: u32 = 0;
        let mut flags: u32 = 0;
        let mut device_position: u64 = 0;
        let mut qpc_position_100ns: u64 = 0;
        unsafe {
            capture_client
                .GetBuffer(
                    &mut data_ptr,
                    &mut frames,
                    &mut flags,
                    Some(&mut device_position),
                    Some(&mut qpc_position_100ns),
                )
                .map_err(|e| format!("IAudioCaptureClient.GetBuffer failed: {e:?}"))?;
        }

        if frames == 0 {
            unsafe { capture_client.ReleaseBuffer(frames) }
                .map_err(|e| format!("IAudioCaptureClient.ReleaseBuffer failed: {e:?}"))?;
            break;
        }

        let mut samples = Vec::with_capacity(frames as usize * channels);
        append_packet_samples_to_f32(in_spec, channels, data_ptr, frames, flags, &mut samples)?;

        unsafe { capture_client.ReleaseBuffer(frames) }
            .map_err(|e| format!("IAudioCaptureClient.ReleaseBuffer failed: {e:?}"))?;

        out.push(TimestampedCapturePacket {
            qpc_position_100ns,
            samples,
        });
    }

    Ok(())
}

#[cfg(windows)]
fn append_packet_samples_to_f32(
    in_spec: CaptureFormat,
    channels: usize,
    data_ptr: *mut u8,
    frames: u32,
    flags: u32,
    out: &mut Vec<f32>,
) -> Result<(), String> {
    use windows::Win32::Media::Audio::AUDCLNT_BUFFERFLAGS_SILENT;

    fn is_aligned_for<T>(ptr: *const u8) -> bool {
        (ptr as usize).is_multiple_of(std::mem::align_of::<T>())
    }

    let samples = frames as usize * channels;
    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
        out.extend(std::iter::repeat_n(0.0, samples));
        return Ok(());
    }

    if data_ptr.is_null() {
        return Err("IAudioCaptureClient.GetBuffer returned null data".to_string());
    }

    unsafe {
        match in_spec.sample_format {
            CaptureSampleFormat::Float32 => {
                let p = data_ptr.cast::<u8>();
                if is_aligned_for::<f32>(p) {
                    let ptr = p.cast::<f32>();
                    let slice = std::slice::from_raw_parts(ptr, samples);
                    out.extend_from_slice(slice);
                } else {
                    let bytes = std::slice::from_raw_parts(p, samples * 4);
                    out.reserve(samples);
                    for chunk in bytes.as_chunks::<4>().0 {
                        out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
                    }
                }
            }
            CaptureSampleFormat::Pcm16 => {
                let p = data_ptr.cast::<u8>();
                out.reserve(samples);
                if is_aligned_for::<i16>(p) {
                    let ptr = p.cast::<i16>();
                    let slice = std::slice::from_raw_parts(ptr, samples);
                    for &v in slice {
                        out.push(v as f32 / 32768.0);
                    }
                } else {
                    let bytes = std::slice::from_raw_parts(p, samples * 2);
                    for chunk in bytes.as_chunks::<2>().0 {
                        let v = i16::from_le_bytes([chunk[0], chunk[1]]);
                        out.push(v as f32 / 32768.0);
                    }
                }
            }
            CaptureSampleFormat::Pcm32 => {
                let valid = in_spec.valid_bits_per_sample.clamp(1, 32) as u32;
                let denom = (1u64 << valid.saturating_sub(1)) as f32;
                let p = data_ptr.cast::<u8>();
                out.reserve(samples);
                if is_aligned_for::<i32>(p) {
                    let ptr = p.cast::<i32>();
                    let slice = std::slice::from_raw_parts(ptr, samples);
                    for &v in slice {
                        out.push((v as f32) / denom);
                    }
                } else {
                    let bytes = std::slice::from_raw_parts(p, samples * 4);
                    for chunk in bytes.as_chunks::<4>().0 {
                        let v = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                        out.push((v as f32) / denom);
                    }
                }
            }
            CaptureSampleFormat::Pcm24 => {
                out.reserve(samples);
                match in_spec.bytes_per_sample {
                    3 => {
                        let bytes = std::slice::from_raw_parts(data_ptr.cast::<u8>(), samples * 3);
                        for chunk in bytes.as_chunks::<3>().0 {
                            let b0 = chunk[0] as u32;
                            let b1 = chunk[1] as u32;
                            let b2 = chunk[2] as u32;
                            let mut vv: i32 = (b0 | (b1 << 8) | (b2 << 16)) as i32;
                            if (vv & 0x0080_0000) != 0 {
                                vv |= !0x00FF_FFFF;
                            }
                            out.push((vv as f32) / 8_388_608.0);
                        }
                    }
                    4 => {
                        let valid = in_spec.valid_bits_per_sample.clamp(1, 32);
                        let shift = 32u32.saturating_sub(valid as u32);
                        let denom = (1u64 << (valid as u32).saturating_sub(1)) as f32;
                        let p = data_ptr.cast::<u8>();
                        if is_aligned_for::<i32>(p) {
                            let ptr = p.cast::<i32>();
                            let slice = std::slice::from_raw_parts(ptr, samples);
                            for &v in slice {
                                let v = (v << shift) >> shift;
                                out.push((v as f32) / denom);
                            }
                        } else {
                            let bytes = std::slice::from_raw_parts(p, samples * 4);
                            for chunk in bytes.as_chunks::<4>().0 {
                                let v =
                                    i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                                let v = (v << shift) >> shift;
                                out.push((v as f32) / denom);
                            }
                        }
                    }
                    _ => return Err("unsupported PCM24 container size".to_string()),
                }
            }
        }
    }

    Ok(())
}
