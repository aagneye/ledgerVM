//! Random numbers for the fuzz tests of three crates, without a new dependency. The same seed
//! gives the same run everywhere.

/// SplitMix64. The number inside is all it remembers, so a failure can name it.
pub struct Random(pub u64);

impl Random {
    /// Starts at `LEDGERVM_FUZZ_SEED`, or at 1.
    pub fn from_env() -> Self {
        Self(setting("LEDGERVM_FUZZ_SEED", 1))
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number from 0 to `end - 1`.
    pub fn below(&mut self, end: usize) -> usize {
        (self.next() % end as u64) as usize
    }
}

/// How long a test runs: `LEDGERVM_FUZZ_ROUNDS`, or this many rounds.
pub fn rounds(default: u64) -> u64 {
    setting("LEDGERVM_FUZZ_ROUNDS", default)
}

fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name).map_or(default, |value| value.parse().unwrap())
}
