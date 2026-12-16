#[path = "../../../benches/common/mod.rs"]
mod common;

use std::{hint::black_box, ops::Mul};

use criterion::{
    BenchmarkGroup, Criterion, Throughput, criterion_group, criterion_main, measurement::WallTime,
};
use gf256::gf::gf2p64;
use ghash::{Block, GHash, universal_hash::UniversalHash};
use kyet_field::{Binary64, Direct128, ExtensionField, Field, Quadratic128, Tower64, Tower128};

use common::{Inputs, SEED, binary64, direct128, quadratic128, tower64, tower128};

const BATCH: usize = 512;
const INVERSE_BATCH: usize = 32;

fn map<T: Copy, U: Copy>(
    group: &mut BenchmarkGroup<'_, WallTime>,
    name: &str,
    input: &[T],
    operation: impl Fn(T) -> U,
) {
    let mut output = vec![operation(input[0]); input.len()];
    group.throughput(Throughput::Elements(input.len() as u64));
    group.bench_function(name, |b| {
        b.iter(|| {
            for (slot, &value) in output.iter_mut().zip(black_box(input)) {
                *slot = operation(value);
            }
            black_box(output.as_slice());
        });
    });
}

fn multiply_chain<F: Copy + Mul<Output = F>>(
    group: &mut BenchmarkGroup<'_, WallTime>,
    seed: F,
    factors: &[F],
) {
    group.throughput(Throughput::Elements(factors.len() as u64));
    group.bench_function("mul_chain", |b| {
        b.iter(|| {
            black_box(factors)
                .iter()
                .copied()
                .fold(black_box(seed), Mul::mul)
        });
    });
}

fn sample_field<F: Field>(c: &mut Criterion, name: &str, sample: fn(&mut Inputs) -> F) {
    let mut inputs = Inputs::new(SEED);
    let pairs = inputs.table(BATCH, |rng| (sample(rng), sample(rng)));
    let values: Vec<_> = pairs.iter().map(|&(left, _)| left).collect();
    let nonzero: Vec<_> = values
        .iter()
        .copied()
        .filter(|value| !value.is_zero())
        .take(INVERSE_BATCH)
        .collect();
    assert_eq!(nonzero.len(), INVERSE_BATCH);

    let mut group = common::flat_group(c, format!("field/{name}"));
    map(&mut group, "add", &pairs, |(left, right)| left + right);
    map(&mut group, "mul", &pairs, |(left, right)| left * right);
    map(&mut group, "square", &values, Field::square);
    map(&mut group, "inverse", &nonzero, |value| {
        value.try_inverse().unwrap()
    });
    multiply_chain(&mut group, nonzero[0], &values);
}

fn compare_gf256(c: &mut Criterion) {
    let mut inputs = Inputs::new(SEED);
    let pairs = inputs.table(BATCH, |rng| (gf2p64(rng.word()), gf2p64(rng.word())));
    let values: Vec<_> = pairs.iter().map(|&(left, _)| left).collect();
    let nonzero: Vec<_> = values
        .iter()
        .copied()
        .filter(|value| value.0 != 0)
        .take(INVERSE_BATCH)
        .collect();

    for &(left, right) in &pairs {
        let a = Binary64::from_bits(left.0).unwrap();
        let b = Binary64::from_bits(right.0).unwrap();
        assert_eq!((a + b).to_bits(), (left + right).0);
        assert_eq!((a * b).to_bits(), (left * right).0);
        assert_eq!(a.square().to_bits(), (left * left).0);
    }
    for &value in &nonzero {
        let reference = Binary64::from_bits(value.0).unwrap().try_inverse().unwrap();
        assert_eq!(reference.to_bits(), value.recip().0);
    }

    let mut group = common::flat_group(c, "field/gf256-gf2p64");
    map(&mut group, "add", &pairs, |(left, right)| left + right);
    map(&mut group, "mul", &pairs, |(left, right)| left * right);
    map(&mut group, "square", &values, |value| value * value);
    map(&mut group, "inverse", &nonzero, gf2p64::recip);
    multiply_chain(&mut group, nonzero[0], &values);
}

fn mixed<B: Field, E: ExtensionField<B>>(
    c: &mut Criterion,
    name: &str,
    base: fn(&mut Inputs) -> B,
    extension: fn(&mut Inputs) -> E,
) {
    let mut inputs = Inputs::new(SEED);
    let pairs = inputs.table(BATCH, |rng| (extension(rng), base(rng)));
    let bases: Vec<_> = pairs.iter().map(|&(_, base)| base).collect();
    let mut group = common::flat_group(c, format!("field/mixed/{name}"));
    map(&mut group, "embed", &bases, E::embed);
    map(&mut group, "mul_base", &pairs, |(value, base)| {
        value.mul_base(base)
    });
    map(&mut group, "embed_and_mul", &pairs, |(value, base)| {
        value * E::embed(base)
    });
}

fn conversions(c: &mut Criterion) {
    fn pair<S: Field, T: Field>(
        c: &mut Criterion,
        name: &str,
        sample: fn(&mut Inputs) -> S,
        scan: impl Fn(S) -> T,
        public: impl Fn(S) -> T,
    ) {
        let values = Inputs::new(SEED).table(65_536, sample);
        assert!(values.iter().all(|&x| scan(x) == public(x)));
        let mut group = common::flat_group(c, format!("field/convert/{name}"));
        map(&mut group, "scan", &values, scan);
        map(&mut group, "public", &values, public);
    }

    pair(
        c,
        "binary64-tower64",
        binary64,
        Binary64::to_tower,
        Binary64::to_tower_public,
    );
    pair(
        c,
        "tower64-binary64",
        tower64,
        Tower64::to_binary,
        Tower64::to_binary_public,
    );
    pair(
        c,
        "direct128-tower128",
        direct128,
        Direct128::to_tower,
        Direct128::to_tower_public,
    );
    pair(
        c,
        "tower128-direct128",
        tower128,
        Tower128::to_direct,
        Tower128::to_direct_public,
    );
    pair(
        c,
        "direct128-quadratic128",
        direct128,
        Direct128::to_quadratic,
        Direct128::to_quadratic_public,
    );
    pair(
        c,
        "quadratic128-direct128",
        quadratic128,
        Quadratic128::to_direct,
        Quadratic128::to_direct_public,
    );
    pair(
        c,
        "quadratic128-tower128",
        quadratic128,
        Quadratic128::to_tower,
        Quadratic128::to_tower_public,
    );
    pair(
        c,
        "tower128-quadratic128",
        tower128,
        Tower128::to_quadratic,
        Tower128::to_quadratic_public,
    );
}

fn to_ghash(word: Direct128) -> [u8; 16] {
    word.to_bits().reverse_bits().to_be_bytes()
}

fn from_ghash(block: &Block) -> Direct128 {
    Direct128::from_bits(u128::from_be_bytes((*block).into()).reverse_bits()).unwrap()
}

fn kyet_ghash(key: &Block, blocks: &[Block]) -> [u8; 16] {
    let key = from_ghash(key);
    let hash = blocks.iter().fold(Direct128::ZERO, |state, block| {
        (state + from_ghash(block)) * key
    });
    to_ghash(hash)
}

fn rustcrypto_ghash(key: &Block, blocks: &[Block]) -> [u8; 16] {
    let mut hash = GHash::new(key);
    hash.update(blocks);
    hash.finalize().into()
}

fn compare_ghash(c: &mut Criterion) {
    let mut inputs = Inputs::new(SEED);
    let key = Block::from(to_ghash(direct128(&mut inputs)));
    let mut group = common::flat_group(c, "workload/ghash");
    for count in [1, 16, 256, 4096] {
        let blocks = inputs.table(count, |rng| Block::from(to_ghash(direct128(rng))));
        assert_eq!(kyet_ghash(&key, &blocks), rustcrypto_ghash(&key, &blocks));
        group.throughput(Throughput::Bytes((count * 16) as u64));
        group.bench_function(criterion::BenchmarkId::new("kyet-direct128", count), |b| {
            b.iter(|| kyet_ghash(black_box(&key), black_box(&blocks)));
        });
        group.bench_function(
            criterion::BenchmarkId::new("rustcrypto-ghash", count),
            |b| {
                b.iter(|| rustcrypto_ghash(black_box(&key), black_box(&blocks)));
            },
        );
    }
}

fn benchmarks(c: &mut Criterion) {
    sample_field(c, "kyet-binary64", binary64);
    compare_gf256(c);
    sample_field(c, "kyet-direct128", direct128);
    sample_field(c, "kyet-quadratic128", quadratic128);
    sample_field(c, "kyet-tower128", tower128);
    mixed(c, "binary64-quadratic128", binary64, quadratic128);
    mixed(c, "tower64-tower128", tower64, tower128);
    conversions(c);
    compare_ghash(c);
}

criterion_group! {
    name = field;
    config = common::criterion();
    targets = benchmarks
}
criterion_main!(field);
