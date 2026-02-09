pub fn soft_limit_conservative(v: f32) -> f32 {
    let v = (v * 0.98).clamp(-8.0, 8.0);
    let drive = 2.0f32;
    (drive * v).tanh() / drive.tanh()
}

pub fn f32_to_pcm16(v: f32) -> i16 {
    let v = v.clamp(-1.0, 1.0);
    let scaled = (v * 32768.0).round();
    let clamped = scaled.clamp(-32768.0, 32767.0);
    clamped as i16
}

pub struct TpdfDither {
    state: u64,
}

impl TpdfDither {
    pub fn new(seed: u64) -> Self {
        let seed = if seed == 0 { 0x9e3779b97f4a7c15 } else { seed };
        Self { state: seed }
    }

    pub fn next_tpdf_1_lsb(&mut self) -> f32 {
        const LSB: f32 = 1.0 / 32768.0;
        (self.next_f32() - self.next_f32()) * LSB
    }

    fn next_f32(&mut self) -> f32 {
        // SplitMix64: small, fast, decent statistical properties for dither.
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^= z >> 31;

        // Use the top 24 bits to build a float in [0, 1).
        let u = (z >> 40) as u32; // 24-bit mantissa
        (u as f32) / ((1u32 << 24) as f32)
    }
}

pub fn seed_from_time() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_limiter_is_finite() {
        for v in [-1000.0f32, -10.0, -1.0, 0.0, 1.0, 10.0, 1000.0] {
            let y = soft_limit_conservative(v);
            assert!(y.is_finite());
        }
    }

    #[test]
    fn dither_is_bounded_to_one_lsb() {
        let mut d = TpdfDither::new(1);
        for _ in 0..10_000 {
            let v = d.next_tpdf_1_lsb();
            assert!(v.is_finite());
            assert!(v.abs() <= (1.0 / 32768.0) + 1e-12);
        }
    }

    #[test]
    fn f32_to_pcm16_clamps_expectedly() {
        assert_eq!(f32_to_pcm16(-2.0), -32768);
        assert_eq!(f32_to_pcm16(2.0), 32767);
        assert_eq!(f32_to_pcm16(0.0), 0);
    }
}
