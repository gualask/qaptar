pub struct SampleQueue {
    buf: Vec<f32>,
    read: usize,
    max_len: usize,
}

impl SampleQueue {
    pub fn new(max_len: usize) -> Self {
        Self {
            buf: Vec::new(),
            read: 0,
            max_len,
        }
    }

    pub fn clear(&mut self) {
        self.buf.clear();
        self.read = 0;
    }

    pub fn available(&self) -> usize {
        self.buf.len().saturating_sub(self.read)
    }

    pub fn push_slice(&mut self, samples: &[f32]) -> usize {
        if samples.is_empty() {
            return 0;
        }

        self.buf.extend_from_slice(samples);
        self.compact_if_needed();

        let mut dropped = 0usize;
        if self.max_len > 0 && self.available() > self.max_len {
            let to_drop = self.available() - self.max_len;
            self.read = self.read.saturating_add(to_drop);
            self.compact_if_needed();
            dropped = to_drop;
        }
        dropped
    }

    pub fn pop_prefix_into(&mut self, out: &mut [f32]) -> usize {
        let avail = self.available();
        let n = avail.min(out.len());
        if n == 0 {
            return 0;
        }

        out[..n].copy_from_slice(&self.buf[self.read..self.read + n]);
        self.read += n;
        self.compact_if_needed();
        n
    }

    fn compact_if_needed(&mut self) {
        const COMPACT_THRESHOLD: usize = 8192;
        if self.read < COMPACT_THRESHOLD {
            return;
        }
        self.buf.drain(0..self.read);
        self.read = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_queue_respects_max_len() {
        let mut q = SampleQueue::new(4);
        q.push_slice(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(q.available(), 4);

        let mut out = [0.0f32; 8];
        let n = q.pop_prefix_into(&mut out);
        assert_eq!(n, 4);
        assert_eq!(&out[..4], &[3.0, 4.0, 5.0, 6.0]);
    }
}
