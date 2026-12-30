//! The random number generator Python's `random` module uses (MT19937), with the same helpers.
//!
//! The glitches of every pointer are drawn from fixed seeds. They were designed with Python, so
//! the same numbers have to come out here, or every pointer would glitch differently.

const N: usize = 624;
const M: usize = 397;

pub struct PyRandom {
    state: [u32; N],
    index: usize,
}

impl PyRandom {
    /// Same as `random.Random(seed)` for a seed that fits in 32 bits.
    pub fn new(seed: u32) -> Self {
        let mut state = [0u32; N];
        state[0] = 19_650_218;
        for i in 1..N {
            state[i] = scramble(state[i - 1]).wrapping_mul(1_812_433_253).wrapping_add(i as u32);
        }
        // Python feeds the seed in as a list of 32-bit words; here that list has one word,
        // so the word's index (which would be added too) is always 0.
        let mut i = 1;
        for _ in 0..N {
            state[i] = (state[i] ^ scramble(state[i - 1]).wrapping_mul(1_664_525)).wrapping_add(seed);
            i = next_index(&mut state, i);
        }
        for _ in 0..N - 1 {
            state[i] = (state[i] ^ scramble(state[i - 1]).wrapping_mul(1_566_083_941)).wrapping_sub(i as u32);
            i = next_index(&mut state, i);
        }
        state[0] = 0x8000_0000;
        Self { state, index: N }
    }

    fn next_u32(&mut self) -> u32 {
        if self.index == N {
            for i in 0..N {
                let y = (self.state[i] & 0x8000_0000) | (self.state[(i + 1) % N] & 0x7fff_ffff);
                let odd = if y & 1 == 1 { 0x9908_b0df } else { 0 };
                self.state[i] = self.state[(i + M) % N] ^ (y >> 1) ^ odd;
            }
            self.index = 0;
        }
        let mut y = self.state[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }

    /// A number in `0..n`, by drawing just enough bits and retrying when the result is too big.
    fn below(&mut self, n: u32) -> u32 {
        assert!(n > 0, "empty range");
        let bits = u32::BITS - n.leading_zeros();
        loop {
            let r = self.next_u32() >> (32 - bits);
            if r < n {
                return r;
            }
        }
    }

    /// `random.randint(low, high)`: both ends included.
    pub fn randint(&mut self, low: i32, high: i32) -> i32 {
        assert!(low <= high, "empty range {low}..={high}");
        low + self.below(high.abs_diff(low) + 1) as i32
    }

    /// `random.choice(items)`.
    pub fn choice<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as u32) as usize]
    }

    /// `random.random()`: a float in `0.0..1.0`.
    pub fn random(&mut self) -> f64 {
        let a = f64::from(self.next_u32() >> 5);
        let b = f64::from(self.next_u32() >> 6);
        (a * 67_108_864.0 + b) / 9_007_199_254_740_992.0
    }
}

fn scramble(previous: u32) -> u32 {
    previous ^ (previous >> 30)
}

fn next_index(state: &mut [u32; N], i: usize) -> usize {
    if i + 1 == N {
        state[0] = state[N - 1];
        1
    } else {
        i + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values printed by Python 3.14 for `random.Random(101)`.
    #[test]
    fn matches_python() {
        let mut rng = PyRandom::new(101);
        assert_eq!([(); 3].map(|()| rng.next_u32()), [2496029389, 3638342495, 836464178]);
        assert_eq!([(); 5].map(|()| rng.randint(3, 19)), [14, 17, 4, 19, 9]);
        assert_eq!([(); 2].map(|()| rng.random()), [0.6020428331322688, 0.9175331092515768]);
        assert_eq!([(); 5].map(|()| rng.choice(&[-1, 1])), [1, -1, 1, 1, -1]);
    }
}
