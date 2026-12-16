use std::time::Duration;

use criterion::{BenchmarkGroup, Criterion, SamplingMode, measurement::WallTime};
use kyet_field::{Binary64, Direct128, Quadratic128, Tower64, Tower128};

pub const SEED: u64 = 0xffc7_451a_8e63_019b;

pub fn criterion() -> Criterion {
    Criterion::default()
        .sample_size(100)
        .warm_up_time(Duration::from_secs(2))
        .measurement_time(Duration::from_secs(4))
}

pub fn flat_group(c: &mut Criterion, name: impl Into<String>) -> BenchmarkGroup<'_, WallTime> {
    let mut group = c.benchmark_group(name);
    group.sampling_mode(SamplingMode::Flat);
    group
}

// SplitMix64 keeps the input stream stable across toolchains and libraries.
pub struct Inputs(u64);

impl Inputs {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn word(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut word = self.0;
        word = (word ^ (word >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        word = (word ^ (word >> 27)).wrapping_mul(0x94d049bb133111eb);
        word ^ (word >> 31)
    }

    pub fn word128(&mut self) -> u128 {
        u128::from(self.word()) | (u128::from(self.word()) << 64)
    }

    pub fn table<T>(&mut self, len: usize, mut sample: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..len).map(|_| sample(self)).collect()
    }
}

pub fn binary64(inputs: &mut Inputs) -> Binary64 {
    Binary64::from_bits(inputs.word()).unwrap()
}

pub fn direct128(inputs: &mut Inputs) -> Direct128 {
    Direct128::from_bits(inputs.word128()).unwrap()
}

pub fn quadratic128(inputs: &mut Inputs) -> Quadratic128 {
    Quadratic128::new(binary64(inputs), binary64(inputs))
}

pub fn tower64(inputs: &mut Inputs) -> Tower64 {
    Tower64::from_bits(inputs.word()).unwrap()
}

pub fn tower128(inputs: &mut Inputs) -> Tower128 {
    Tower128::from_bits(inputs.word128()).unwrap()
}
