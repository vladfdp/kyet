//! Parallel hybrid versus the compact parallel plan on unshifted Cantor prefixes.
#[allow(dead_code)]
#[path = "../../../crates/polynomial/examples/ntt_million_pmull/kernel.rs"]
mod kernel;
use kernel::{Plan64, Plan128, Schedule};
use kyet_field::{Binary64, Binary128, Field};
use kyet_polynomial::AdditiveNtt;
use rayon::prelude::*;
use std::{hint::black_box, time::Instant};

const LOG: usize = 20;
const N: usize = 1 << LOG;

fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

// Split the first few levels along corresponding quarters, then give
// each contiguous range a serial traversal through all remaining levels.
fn hybrid<F: Send>(
    data: &mut [F],
    ranges: usize,
    grain: usize,
    stripe: impl Fn([&mut [F]; 4], usize) + Sync,
    finish: impl Fn(&mut [F], usize) + Sync,
) {
    let stride = N / ranges;
    let mut size = N;
    while size > stride {
        let h = size / 4;
        data.par_chunks_mut(size)
            .enumerate()
            .for_each(|(j, chunk)| {
                let (lo, hi) = chunk.split_at_mut(2 * h);
                let (a, b) = lo.split_at_mut(h);
                let (c, d) = hi.split_at_mut(h);
                (
                    a.par_chunks_mut(grain),
                    b.par_chunks_mut(grain),
                    c.par_chunks_mut(grain),
                    d.par_chunks_mut(grain),
                )
                    .into_par_iter()
                    .for_each(|(a, b, c, d)| stripe([a, b, c, d], j));
            });
        size = h;
    }
    assert_eq!(size, stride);
    data.par_chunks_mut(stride)
        .enumerate()
        .for_each(|(j, row)| finish(row, j * stride));
}

macro_rules! compare {
    ($run:ident,$f:ty,$plan:ty,$bits:literal) => {
        fn $run(method: usize, rounds: usize, reverse: bool) {
            let mut seed = 0x5ab1_c6e4_71f0_b265;
            let source = (0..N)
                .map(|i| {
                    let x = match i {
                        0 => 0,
                        1 => u128::MAX,
                        2..=129 => 1u128 << (i - 2),
                        _ => u128::from(next(&mut seed)) << 64 | u128::from(next(&mut seed)),
                    };
                    <$f>::from_bits(x as _).unwrap()
                })
                .collect::<Vec<_>>();
            let domain = AdditiveNtt::<$f>::cantor(LOG, <$f>::ZERO).unwrap();
            let base = domain.prepare_radix4();
            let mut expected = source.clone();
            domain.forward(&mut expected).unwrap();
            let mut data = source.clone();
            let plan = <$plan>::with(
                LOG,
                Schedule {
                    method,
                    radix: 2,
                    tile: 12,
                    unroll: 16,
                    eager: false,
                },
            );
            let mut cases = [(16, 512), (16, 1024), (64, 512), (64, 1024), (256, 512), (256, 1024)];
            if reverse {
                cases.reverse();
            }
            for (ranges, grain) in cases {
                let mut measure = |candidate: bool| {
                    data.copy_from_slice(&source);
                    let start = Instant::now();
                    let v = black_box(&mut data[..]);
                    if candidate {
                        hybrid(
                            v,
                            ranges,
                            grain,
                            |a, block| plan.stripe(a, block),
                            |s, start| plan.finish(s, start),
                        );
                    } else {
                        base.forward_parallel(v).unwrap();
                    }
                    black_box(&data);
                    let ns = start.elapsed().as_nanos();
                    assert!(data == expected, "bits={} method={method} candidate={candidate} ranges={ranges} grain={grain}", $bits);
                    ns
                };
                measure(reverse);
                measure(!reverse);
                for i in 0..rounds {
                    let first = reverse ^ (i % 2 == 1);
                    let x = measure(first);
                    let y = measure(!first);
                    let (baseline, candidate) = if first { (y, x) } else { (x, y) };
                    println!(
                        "{}\t{}\t{method}\t{ranges}\t{grain}\t{}\t{i}\t{}\t{baseline}\t{candidate}",
                        $bits, rayon::current_num_threads(), reverse as u8, first as u8,
                    );
                }
            }
        }
    };
}
compare!(run64, Binary64, Plan64, 64);
compare!(run128, Binary128, Plan128, 128);

fn main() {
    let rounds: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    println!(
        "bits\tworkers\tmethod\tranges\tgrain\treverse\tround\tcandidate_first\tbaseline_ns\tcandidate_ns"
    );
    for reverse in [false, true] {
        for workers in if reverse { [8, 4] } else { [4, 8] } {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(workers)
                .build()
                .unwrap();
            pool.install(|| {
                if reverse {
                    run128(5, rounds, reverse);
                    run128(4, rounds, reverse);
                    run64(0, rounds, reverse);
                } else {
                    run64(0, rounds, reverse);
                    run128(4, rounds, reverse);
                    run128(5, rounds, reverse);
                }
            });
        }
    }
}
