//! How a capture callback hands samples to the recording thread: through a
//! lock-free ring, so the audio thread neither allocates nor waits. A callback
//! that finds the ring full drops what does not fit, in whole frames, and
//! counts it.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rtrb::RingBuffer;

/// The audio thread's end.
pub(super) struct CaptureWriter {
    producer: rtrb::Producer<f32>,
    channels: usize,
    dropped: Arc<AtomicUsize>,
}

/// The recording thread's end.
pub(super) struct CaptureReader {
    consumer: rtrb::Consumer<f32>,
    channels: usize,
    dropped: Arc<AtomicUsize>,
}

/// A ring holding `capacity_frames` frames of `channels` interleaved samples.
pub(super) fn capture_ring(
    channels: usize,
    capacity_frames: usize,
) -> (CaptureWriter, CaptureReader) {
    let channels = channels.max(1);
    let capacity = capacity_frames.max(1).saturating_mul(channels);
    let (mut producer, mut consumer) = RingBuffer::new(capacity);
    // Touch every page now: a page fault on the audio thread's first writes
    // can overrun the callback's deadline.
    if let Ok(chunk) = producer.write_chunk_uninit(capacity) {
        chunk.fill_from_iter(std::iter::repeat(0.0));
    }
    if let Ok(chunk) = consumer.read_chunk(capacity) {
        chunk.commit_all();
    }
    let dropped = Arc::new(AtomicUsize::new(0));
    (
        CaptureWriter {
            producer,
            channels,
            dropped: Arc::clone(&dropped),
        },
        CaptureReader {
            consumer,
            channels,
            dropped,
        },
    )
}

impl CaptureWriter {
    /// Writes the whole frames of `samples`, `len` interleaved samples long,
    /// that fit, and counts the rest as dropped.
    pub(super) fn push(&mut self, len: usize, samples: impl IntoIterator<Item = f32>) {
        let fit = len.min(self.producer.slots()) / self.channels * self.channels;
        if fit > 0
            && let Ok(chunk) = self.producer.write_chunk_uninit(fit)
        {
            chunk.fill_from_iter(samples.into_iter().take(fit));
        }
        if fit < len {
            self.dropped.fetch_add(len - fit, Ordering::Relaxed);
        }
    }

    /// Counts a callback's samples that could not be read at all.
    pub(super) fn drop_samples(&self, len: usize) {
        self.dropped.fetch_add(len, Ordering::Relaxed);
    }
}

impl CaptureReader {
    /// Replaces `out` with every whole frame waiting in the ring; returns how
    /// many samples that is.
    pub(super) fn read_into(&mut self, out: &mut Vec<f32>) -> usize {
        out.clear();
        let len = self.consumer.slots() / self.channels * self.channels;
        if let Ok(chunk) = self.consumer.read_chunk(len) {
            let (first, second) = chunk.as_slices();
            out.extend_from_slice(first);
            out.extend_from_slice(second);
            chunk.commit_all();
        }
        len
    }

    /// Discards what is waiting in the ring.
    pub(super) fn clear(&mut self) {
        let len = self.consumer.slots();
        if let Ok(chunk) = self.consumer.read_chunk(len) {
            chunk.commit_all();
        }
    }

    /// The samples the writer dropped because the ring was full.
    pub(super) fn dropped_samples(&self) -> usize {
        self.dropped.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_pass_through_in_order_and_in_whole_frames() {
        let (mut writer, mut reader) = capture_ring(2, 4);
        let mut out = Vec::new();

        writer.push(4, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(reader.read_into(&mut out), 4);
        assert_eq!(out, [1.0, 2.0, 3.0, 4.0]);

        // Wraps around the end of the ring.
        writer.push(6, [5.0, 6.0, 7.0, 8.0, 9.0, 10.0]);
        assert_eq!(reader.read_into(&mut out), 6);
        assert_eq!(out, [5.0, 6.0, 7.0, 8.0, 9.0, 10.0]);
        assert_eq!(reader.read_into(&mut out), 0);
        assert!(out.is_empty());
        assert_eq!(reader.dropped_samples(), 0);
    }

    #[test]
    fn a_full_ring_drops_whole_frames_and_counts_them() {
        let (mut writer, mut reader) = capture_ring(2, 2);
        let mut out = Vec::new();

        writer.push(6, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(reader.dropped_samples(), 2);
        writer.push(2, [7.0, 8.0]);
        assert_eq!(reader.dropped_samples(), 4);

        reader.read_into(&mut out);
        assert_eq!(out, [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn clear_discards_what_is_waiting() {
        let (mut writer, mut reader) = capture_ring(1, 4);
        let mut out = Vec::new();

        writer.push(3, [1.0, 2.0, 3.0]);
        reader.clear();
        writer.push(1, [4.0]);
        reader.read_into(&mut out);
        assert_eq!(out, [4.0]);
    }
}
