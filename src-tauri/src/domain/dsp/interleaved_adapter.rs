use rubato::audioadapter::{Adapter, AdapterMut};

pub struct InterleavedSliceAdapter<'a, T> {
    buf: &'a [T],
    frames: usize,
    channels: usize,
}

impl<'a, T> InterleavedSliceAdapter<'a, T> {
    pub fn new(buf: &'a [T], channels: usize, frames: usize) -> Self {
        debug_assert!(channels > 0);
        debug_assert!(buf.len() >= channels.saturating_mul(frames));
        Self {
            buf,
            frames,
            channels,
        }
    }
}

unsafe impl<'a, T> Adapter<'a, T> for InterleavedSliceAdapter<'a, T>
where
    T: Copy + 'a,
{
    unsafe fn read_sample_unchecked(&self, channel: usize, frame: usize) -> T {
        let index = frame * self.channels + channel;
        *self.buf.get_unchecked(index)
    }

    fn channels(&self) -> usize {
        self.channels
    }

    fn frames(&self) -> usize {
        self.frames
    }
}

pub struct InterleavedMutSliceAdapter<'a, T> {
    buf: &'a mut [T],
    frames: usize,
    channels: usize,
}

impl<'a, T> InterleavedMutSliceAdapter<'a, T> {
    pub fn new(buf: &'a mut [T], channels: usize, frames: usize) -> Self {
        debug_assert!(channels > 0);
        debug_assert!(buf.len() >= channels.saturating_mul(frames));
        Self {
            buf,
            frames,
            channels,
        }
    }
}

unsafe impl<'a, T> Adapter<'a, T> for InterleavedMutSliceAdapter<'a, T>
where
    T: Copy + 'a,
{
    unsafe fn read_sample_unchecked(&self, channel: usize, frame: usize) -> T {
        let index = frame * self.channels + channel;
        *self.buf.get_unchecked(index)
    }

    fn channels(&self) -> usize {
        self.channels
    }

    fn frames(&self) -> usize {
        self.frames
    }
}

unsafe impl<'a, T> AdapterMut<'a, T> for InterleavedMutSliceAdapter<'a, T>
where
    T: Copy + 'a,
{
    unsafe fn write_sample_unchecked(&mut self, channel: usize, frame: usize, value: &T) -> bool {
        let index = frame * self.channels + channel;
        *self.buf.get_unchecked_mut(index) = *value;
        false
    }
}
