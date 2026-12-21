// Adapted from Godot Engine (MIT): core/math/random_pcg.h, core/math/random_pcg.cpp. See LICENSES/godot-LICENSE.txt
// PCG32 from thirdparty/misc/pcg.cpp, (c) 2014 M.E. O'Neill (Apache-2.0). See LICENSES/pcg-LICENSE.txt
//! Seeded PCG32 random numbers, bit-exact with Godot's `RandomNumberGenerator`.
//! No `randomize()`: the simulation is deterministic, so callers always pass a seed.

/// Godot's default stream (`PCG_DEFAULT_INC_64`).
const DEFAULT_INC: u64 = 1442695040888963407;
/// Godot's `CMP_EPSILON`, a double even in float code.
const CMP_EPSILON: f64 = 0.00001;

/// A PCG32 generator. Same seed, same sequence, on every run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u64,
    inc: u64,
    seed: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng {
            state: 0,
            inc: (DEFAULT_INC << 1) | 1,
            seed,
        };
        rng.set_seed(seed);
        rng
    }

    /// Restarts the sequence from `seed` (`pcg32_srandom_r`).
    pub fn set_seed(&mut self, seed: u64) {
        self.seed = seed;
        self.state = 0;
        self.randi();
        self.state = self.state.wrapping_add(seed);
        self.randi();
    }

    /// The seed the current sequence started from.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Where the sequence is now; `set_state` returns to it.
    pub fn state(&self) -> u64 {
        self.state
    }

    pub fn set_state(&mut self, state: u64) {
        self.state = state;
    }

    /// A uniform `u32` (`pcg32_random_r`, XSH RR output).
    pub fn randi(&mut self) -> u32 {
        let old = self.state;
        self.state = old
            .wrapping_mul(6364136223846793005)
            .wrapping_add(self.inc | 1);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        xorshifted.rotate_right((old >> 59) as u32)
    }

    /// Uniform in `0..bound` without modulo bias (`pcg32_boundedrand_r`).
    fn bounded(&mut self, bound: u32) -> u32 {
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let r = self.randi();
            if r >= threshold {
                return r % bound;
            }
        }
    }

    /// Uniform in `[0, 1]`: one draw is the fraction bits, another's leading zeros the exponent.
    pub fn randf(&mut self) -> f32 {
        let proto_exp_offset = self.randi();
        if proto_exp_offset == 0 {
            return 0.0;
        }
        let exp = -32 - proto_exp_offset.leading_zeros() as i32;
        // ldexp by building 2^exp from bits: exact, and exp >= -63 stays a normal f32.
        (self.randi() | 0x8000_0001) as f32 * f32::from_bits(((127 + exp) as u32) << 23)
    }

    /// Uniform between `from` and `to`.
    pub fn randf_range(&mut self, from: f32, to: f32) -> f32 {
        self.randf() * (to - from) + from
    }

    /// Uniform integer between `from` and `to`, both included, in either order.
    pub fn randi_range(&mut self, from: i32, to: i32) -> i32 {
        if from == to {
            return from;
        }
        let min = from.min(to) as i64;
        let diff = (from.max(to) as i64 - min) as u32;
        let offset = if diff == u32::MAX {
            self.randi() // diff + 1 would overflow: every u32 is in range.
        } else {
            self.bounded(diff + 1)
        };
        (offset as i64 + min) as i32
    }

    /// Normally distributed (Box-Muller); Godot's defaults are `mean = 0`, `deviation = 1`.
    pub fn randfn(&mut self, mean: f32, deviation: f32) -> f32 {
        let mut temp = self.randf();
        if (temp as f64) < CMP_EPSILON {
            temp = (temp as f64 + CMP_EPSILON) as f32; // keeps ln() finite
        }
        let angle = std::f32::consts::TAU * self.randf();
        // Godot widens to f64 at `-2.0 * log`; doing the same keeps results bit-identical.
        let radius = (-2.0 * temp.ln() as f64).sqrt();
        (mean as f64 + deviation as f64 * (angle.cos() as f64 * radius)) as f32
    }
}
