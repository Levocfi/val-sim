/// Implements a fast 64-bit WyRand generator for hot-loop Monte Carlo sampling.
#[derive(Debug, Clone, Copy)]
pub struct WyRand {
    state: u64,
}

impl WyRand {
    #[inline]
    pub const fn new(seed: u64) -> Self {
        Self {
            state: seed ^ 0x9e37_79b9_7f4a_7c15,
        }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0xa076_1d64_78bd_642f);
        let wide =
            u128::from(self.state).wrapping_mul(u128::from(self.state ^ 0xe703_7ed1_a0b4_28db));
        ((wide >> 64) ^ wide) as u64
    }

    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        (bits as f32) * (1.0 / 16_777_216.0)
    }

    /// Returns a branchless Irwin-Hall standard normal `N(0, 1)` approximation.
    #[inline]
    pub fn next_normal(&mut self) -> f32 {
        let r = self.next_u64();
        let u0 = (r & 0x3ff) as i32;
        let u1 = ((r >> 10) & 0x3ff) as i32;
        let u2 = ((r >> 20) & 0x3ff) as i32;
        let u3 = ((r >> 30) & 0x3ff) as i32;
        let u4 = ((r >> 40) & 0x3ff) as i32;
        let u5 = ((r >> 50) & 0x3ff) as i32;
        ((u0 + u1 + u2 + u3 + u4 + u5 - 3069) as f32) * 0.001_381_068_7
    }
}
