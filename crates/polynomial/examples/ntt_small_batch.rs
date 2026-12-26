//! Public interleaved small-field additive NTT timing.
//!
//! Compare existing batch methods with reusable and per-call prepared plans.
//! Inputs use the same domain and table order as the ntt_small field example.

use kyet_field::{Tower8, Tower16};
use kyet_polynomial::AdditiveNtt;
use std::{hint::black_box, time::Instant};

#[derive(Debug, Clone, Copy)]
enum Mode {
    Ordinary,
    Prepared,
    PrepareAndRun,
}

const ROUNDS: usize = 11;

fn run<F: Copy + Eq>(
    bits: usize,
    m: usize,
    width: usize,
    data: &[F],
    reverse: bool,
    transform: impl Fn(Mode, bool, &mut [F]),
) {
    let modes = [Mode::Ordinary, Mode::Prepared, Mode::PrepareAndRun];
    let mut expected = data.to_vec();
    transform(modes[0], false, &mut expected);
    for mode in modes {
        let mut work = data.to_vec();
        transform(mode, false, &mut work);
        assert!(work == expected, "{mode:?} forward output mismatch");
        transform(mode, true, &mut work);
        assert!(work == data, "{mode:?} inverse output mismatch");
    }
    let count = 65536usize.div_ceil(m * data.len());
    let mut batch = data.repeat(count);
    for inverse in [reverse, !reverse] {
        let mut times = [[0u128; 3]; ROUNDS];
        for (i, samples) in times.iter_mut().enumerate() {
            for j in 0..3 {
                let idx = if reverse {
                    2 - (i + j) % 3
                } else {
                    (i + j) % 3
                };
                for v in batch.chunks_exact_mut(data.len()) {
                    v.copy_from_slice(data);
                }
                let start = Instant::now();
                for v in black_box(&mut batch).chunks_exact_mut(data.len()) {
                    transform(modes[idx], inverse, v);
                }
                black_box(&batch);
                samples[idx] = start.elapsed().as_nanos() / count as u128;
            }
        }
        let op = if inverse { "inverse" } else { "forward" };
        for (idx, mode) in modes.iter().enumerate() {
            let mut sorted = times.map(|row| row[idx]);
            sorted.sort_unstable();
            let mut ratios = times.map(|row| row[0] * 1_000_000 / row[idx]);
            ratios.sort_unstable();
            print!(
                "{op}\t{bits}\t{m}\t{width}\t{mode:?}\t{}\t{:.6}",
                sorted[ROUNDS / 2],
                ratios[ROUNDS / 2] as f64 / 1e6
            );
            for row in times {
                print!("\t{}", row[idx]);
            }
            println!();
        }
    }
}

macro_rules! workload {
    ($field:ty,$bits:expr,$m:expr,$width:expr,$reverse:expr) => {{
        let word = |x: usize| <$field>::from_bits(x as _).unwrap();
        let basis = (0..$m).map(|i| word(1 << i)).collect::<Vec<_>>();
        let plan = AdditiveNtt::new(&basis, word(0xb6a7)).unwrap();
        let prepared = plan.prepare_batch();
        let mut x = 0xffc7_451a_8e63_019bu64;
        let data = (0..plan.size() * $width)
            .map(|i| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                word(match i % 257 {
                    0 => 0,
                    1 => usize::MAX,
                    _ => x as usize,
                })
            })
            .collect::<Vec<_>>();
        run(
            $bits,
            $m,
            $width,
            &data,
            $reverse,
            |mode, inverse, values| {
                match (mode, inverse) {
                    (Mode::Ordinary, false) => plan.forward_batch(values, $width),
                    (Mode::Ordinary, true) => plan.inverse_batch(values, $width),
                    (Mode::Prepared, false) => prepared.forward_batch(values, $width),
                    (Mode::Prepared, true) => prepared.inverse_batch(values, $width),
                    (Mode::PrepareAndRun, false) => {
                        black_box(&plan.prepare_batch()).forward_batch(values, $width)
                    }
                    (Mode::PrepareAndRun, true) => {
                        black_box(&plan.prepare_batch()).inverse_batch(values, $width)
                    }
                }
                .unwrap();
            },
        );
    }};
}

fn main() {
    let reverse = std::env::args().any(|arg| arg == "--reverse");
    let mut cases = vec![
        (8, 8, 1),
        (8, 8, 7),
        (8, 8, 8),
        (8, 8, 15),
        (8, 8, 16),
        (8, 8, 17),
        (8, 8, 31),
        (8, 8, 32),
        (8, 8, 64),
        (8, 8, 256),
        (16, 8, 1),
        (16, 8, 16),
        (16, 12, 1),
        (16, 12, 3),
        (16, 12, 8),
        (16, 12, 15),
        (16, 12, 16),
        (16, 12, 17),
        (16, 12, 32),
        (16, 12, 64),
        (16, 16, 1),
        (16, 16, 16),
    ];
    if reverse {
        cases.reverse();
    }
    print!("op\tbits\tlog_n\twidth\tmethod\tmedian_ns\tspeedup");
    for i in 1..=ROUNDS {
        print!("\tns_{i}");
    }
    println!();
    for (bits, m, width) in cases {
        match bits {
            8 => workload!(Tower8, 8, m, width, reverse),
            16 => workload!(Tower16, 16, m, width, reverse),
            _ => unreachable!(),
        }
    }
}
