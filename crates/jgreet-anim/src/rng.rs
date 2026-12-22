//! Tiny xorshift64* generator (from fifo's `life.rs`, vendored in gayncmpcpp). Decorative use
//! only: never for anything security-related.

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // A zero state would stick at zero.
        Rng(seed ^ 0x9e37_79b9_7f4a_7c15 | 1)
    }

    /// Seed from the clock, for variety between runs.
    pub fn from_time() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        Rng::new(nanos)
    }

    /// Uniform in 0..1.
    pub fn random(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform in 0..n (0 when n is 0).
    pub fn below(&mut self, n: usize) -> usize {
        ((self.random() * n as f64) as usize).min(n.saturating_sub(1))
    }

    pub fn fork(&mut self) -> Rng {
        Rng::new((self.random() * u64::MAX as f64) as u64)
    }
}
