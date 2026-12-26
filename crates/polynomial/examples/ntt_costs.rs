//! Measure representation changes and Rayon scaling on identical inputs.
//!
//! Run `cargo run -p kyet-polynomial --release --example ntt_costs --features parallel`
//! from the workspace root. Append `-- --reverse` for the counterbalanced run.

use kyet_field::{Binary64, Binary128, Field, Tower64, Tower128};
use kyet_polynomial::AdditiveNtt;
use std::{hint::black_box, time::Instant};

fn words() -> impl Iterator<Item = u128> {
    let mut state = 0x61e8_4341_839d_b241u64;
    let mut next = move || {
        state = state.wrapping_add(0x9e3779b97f4a7c15);
        let x = (state ^ (state >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        x ^ (x >> 31)
    };
    std::iter::from_fn(move || Some(u128::from(next()) << 64 | u128::from(next())))
}

struct Case {
    kind: &'static str,
    bits: usize,
    workers: usize,
    reverse: bool,
}

impl Case {
    fn compare<F: Field>(
        &self,
        input: &[F],
        mut baseline: impl FnMut(&mut [F]),
        mut candidate: impl FnMut(&mut [F]),
    ) {
        let n = input.len();
        let mut a = input.to_vec();
        let mut b = a.clone();
        let repeat = (2048 / n).max(1);
        let time = |data: &mut [F], run: &mut dyn FnMut(&mut [F])| {
            data.copy_from_slice(input);
            let start = Instant::now();
            for _ in 0..repeat {
                run(black_box(data));
            }
            start.elapsed().as_nanos() / repeat as u128
        };
        baseline(&mut a);
        candidate(&mut b);
        assert_eq!(a, b);
        for sample in 0..15 {
            let (before, after);
            if self.reverse ^ (sample % 2 == 1) {
                after = time(&mut b, &mut candidate);
                before = time(&mut a, &mut baseline);
            } else {
                before = time(&mut a, &mut baseline);
                after = time(&mut b, &mut candidate);
            }
            assert_eq!(a, b);
            println!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                self.kind, self.bits, n, self.workers, repeat, sample, before, after
            );
        }
    }
}

fn tower(reverse: bool) {
    macro_rules! time_tower {
        ($base:ty, $tower:ty, $bits:literal) => {{
            let mut sizes = [8, 10, 12, 14];
            if reverse {
                sizes.reverse();
            }
            for m in sizes {
                let plan = AdditiveNtt::<$base>::cantor(m, <$base>::from_bits(0x1234fedc).unwrap())
                    .unwrap();
                let basis = plan
                    .basis()
                    .iter()
                    .map(|x| x.to_tower())
                    .collect::<Vec<_>>();
                let native = AdditiveNtt::new(&basis, plan.shift().to_tower()).unwrap();
                let input = words()
                    .take(plan.size())
                    .map(|x| <$tower>::from_bits(x as _).unwrap())
                    .collect::<Vec<_>>();
                let mut scratch = vec![<$base>::ZERO; plan.size()];
                let case = Case {
                    kind: "tower",
                    bits: $bits,
                    workers: 1,
                    reverse,
                };
                case.compare(
                    &input,
                    |v| native.forward(v).unwrap(),
                    |v| plan.forward_tower(v, &mut scratch).unwrap(),
                );
                let case = Case {
                    kind: "tower_alloc",
                    ..case
                };
                case.compare(
                    &input,
                    |v| plan.forward_tower(v, &mut scratch).unwrap(),
                    |v| {
                        let mut work = vec![<$base>::ZERO; v.len()];
                        plan.forward_tower(v, &mut work).unwrap();
                        black_box(work);
                    },
                );
            }
        }};
    }
    time_tower!(Binary64, Tower64, 64);
    time_tower!(Binary128, Tower128, 128);
}

#[cfg(feature = "parallel")]
fn parallel(reverse: bool) {
    macro_rules! scaling {
        ($field:ty,$bits:literal) => {{
            let mut sizes = [12, 14, 16, 18, 20, 22];
            let mut threads = [2, 4, 6, 8];
            if reverse {
                sizes.reverse();
                threads.reverse();
            }
            for m in sizes {
                let plan =
                    AdditiveNtt::<$field>::cantor(m, <$field>::from_bits(0x1234fedc).unwrap())
                        .unwrap();
                let input = words()
                    .take(plan.size())
                    .map(|x| <$field>::from_bits(x as _).unwrap())
                    .collect::<Vec<_>>();
                for workers in threads {
                    let pool = rayon::ThreadPoolBuilder::new()
                        .num_threads(workers)
                        .build()
                        .unwrap();
                    let case = Case {
                        kind: "parallel",
                        bits: $bits,
                        workers,
                        reverse,
                    };
                    case.compare(
                        &input,
                        |v| plan.forward(v).unwrap(),
                        |v| pool.install(|| plan.forward_parallel(v).unwrap()),
                    );
                }
            }
        }};
    }
    scaling!(Binary64, 64);
    scaling!(Binary128, 128);
}

fn main() {
    let reverse = std::env::args().any(|arg| arg == "--reverse");
    println!("workload\tbits\tpoints\tworkers\trepeats\tsample\tbaseline_ns\tcandidate_ns");
    if std::env::args().any(|arg| arg == "--maps") {
        tower_maps(reverse);
        return;
    }
    if !std::env::args().any(|arg| arg == "--skip-tower") {
        tower(reverse);
    }
    #[cfg(feature = "parallel")]
    if !std::env::args().any(|arg| arg == "--skip-parallel") {
        parallel(reverse);
    }
}

// Compare both conversion directions together, then show how they affect a full NTT.
fn tower_maps(reverse: bool) {
    macro_rules! measure {
        ($base:ty,$tower:ty,$bits:literal) => {{
            let mut sizes = [8, 12, 16, 20];
            if reverse {
                sizes.reverse();
            }
            for m in sizes {
                let plan = AdditiveNtt::<$base>::cantor(m, <$base>::from_bits(0x1234fedc).unwrap())
                    .unwrap();
                let input = words()
                    .take(plan.size())
                    .map(|x| <$tower>::from_bits(x as _).unwrap())
                    .collect::<Vec<_>>();
                let mut a = vec![<$base>::ZERO; plan.size()];
                let mut b = a.clone();
                let mut c = Case {
                    kind: "maps",
                    bits: $bits,
                    workers: 1,
                    reverse,
                };
                c.compare(
                    &input,
                    |v| {
                        for (dst, x) in a.iter_mut().zip(v.iter()) {
                            *dst = x.to_binary();
                        }
                        for (dst, x) in v.iter_mut().zip(black_box(&a)) {
                            *dst = x.to_tower();
                        }
                    },
                    |v| {
                        <$tower>::to_binary_slice(v, &mut b).unwrap();
                        <$base>::to_tower_slice(black_box(&b), v).unwrap();
                    },
                );
                c.kind = "tower_bulk";
                c.compare(
                    &input,
                    |v| {
                        for (dst, x) in a.iter_mut().zip(v.iter()) {
                            *dst = x.to_binary();
                        }
                        plan.forward(&mut a).unwrap();
                        for (dst, x) in v.iter_mut().zip(&a) {
                            *dst = x.to_tower();
                        }
                    },
                    |v| plan.forward_tower(v, &mut b).unwrap(),
                );
                c.kind = "tower_public";
                c.compare(
                    &input,
                    |v| plan.forward_tower(v, &mut a).unwrap(),
                    |v| plan.forward_tower_public(v, &mut b).unwrap(),
                );
            }
        }};
    }
    measure!(Binary64, Tower64, 64);
    measure!(Binary128, Tower128, 128);
}
