use crate::shared::audio::dsp::SampleQueue;

/// Mic samples queue plus its absolute timeline anchor.
///
/// The anchor (`start_sample`) represents the absolute sample index of the
/// first sample currently present in the queue.
pub(in super::super) struct MicQueueTimeline {
    queue: SampleQueue,
    // Absolute sample index of the first sample currently stored in `queue`.
    start_sample: Option<i64>,
    scratch: Vec<f32>,
}

impl MicQueueTimeline {
    /// Creates a timeline with bounded queue capacity.
    pub(in super::super) fn new(max_samples: usize) -> Self {
        Self {
            queue: SampleQueue::new(max_samples),
            start_sample: None,
            scratch: Vec::new(),
        }
    }

    pub(in super::super) fn available(&self) -> usize {
        self.queue.available()
    }

    pub(in super::super) fn clear(&mut self) {
        self.queue.clear();
        self.start_sample = None;
    }

    pub(in super::super) fn queue_mut(&mut self) -> &mut SampleQueue {
        &mut self.queue
    }

    /// Returns the absolute sample index of the first queued sample.
    pub(in super::super) fn start_sample(&self) -> Option<i64> {
        self.start_sample
    }

    /// Sets the absolute sample index of the first queued sample.
    pub(in super::super) fn set_start_sample(&mut self, start_sample: Option<i64>) {
        self.start_sample = start_sample;
    }

    /// Advances the start index after removing or discarding `samples`.
    pub(in super::super) fn advance_start_by_samples(&mut self, samples: usize) {
        if samples == 0 {
            return;
        }
        if let Some(start) = self.start_sample {
            self.start_sample = Some(start.saturating_add(samples as i64));
        }
        // Keep timeline and queue consistent: empty queue has no anchor.
        if self.queue.available() == 0 {
            self.start_sample = None;
        }
    }

    pub(in super::super) fn shift_start_by_samples(&mut self, samples: i64) {
        if let Some(start) = self.start_sample {
            self.start_sample = Some(start.saturating_add(samples));
        }
    }

    /// Pushes silence into the queue and returns dropped samples due to capacity.
    pub(in super::super) fn push_zeros(&mut self, samples: usize) -> usize {
        if samples == 0 {
            return 0;
        }
        self.scratch.clear();
        self.scratch.resize(samples, 0.0);
        let dropped = self.queue.push_slice(&self.scratch);
        self.advance_start_by_samples(dropped);
        dropped
    }

    pub(in super::super) fn push_slice(&mut self, samples: &[f32]) -> usize {
        let dropped = self.queue.push_slice(samples);
        self.advance_start_by_samples(dropped);
        dropped
    }

    /// Drops a prefix from the queue while keeping timeline anchor consistent.
    pub(in super::super) fn drop_prefix(&mut self, samples: usize) {
        if samples == 0 {
            return;
        }
        self.scratch.clear();
        self.scratch.resize(samples, 0.0);
        let popped = self.queue.pop_prefix_into(&mut self.scratch);
        self.advance_start_by_samples(popped);
    }

    /// Pops a prefix into `out` and returns number of samples popped.
    pub(in super::super) fn pop_prefix_into(&mut self, out: &mut [f32]) -> usize {
        let popped = self.queue.pop_prefix_into(out);
        self.advance_start_by_samples(popped);
        popped
    }
}
