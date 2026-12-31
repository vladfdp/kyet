//! Alternating paired timings and full-output verification.

use super::kernel::{Plan64, Plan128, Schedule};
use kyet_field::{Binary64, Binary128, Field};
use kyet_polynomial::AdditiveNtt;
use std::{hint::black_box, time::Instant};

fn choices(phase: usize) -> Vec<Schedule> {
    let mut list = Vec::new();
    for method in 0..6 {
        for eager in [false, true] {
            let cases: &[(usize, usize, usize)] = match phase {
                0 => &[
                    (2, 12, 2),
                    (2, 10, 8),
                    (2, 10, 16),
                    (3, 12, 1),
                    (3, 11, 1),
                    (4, 12, 1),
                    (5, 11, 4),
                    (6, 12, 16),
                ],
                1 => &[
                    (2, 12, 1),
                    (2, 12, 2),
                    (2, 12, 4),
                    (2, 12, 8),
                    (2, 12, 16),
                    (2, 8, 2),
                    (2, 10, 2),
                    (2, 10, 8),
                    (2, 10, 16),
                    (2, 14, 2),
                    (2, 20, 2),
                    (3, 9, 1),
                    (3, 10, 1),
                    (3, 11, 1),
                    (3, 12, 1),
                    (3, 14, 1),
                    (3, 20, 1),
                    (4, 8, 1),
                    (4, 12, 1),
                    (4, 20, 1),
                    (5, 11, 2),
                    (5, 13, 4),
                    (5, 11, 16),
                    (6, 10, 2),
                    (6, 12, 2),
                    (6, 12, 16),
                ],
                _ => unreachable!(),
            };
            for &(radix, tile, unroll) in cases {
                list.push(Schedule {
                    method,
                    radix,
                    tile,
                    unroll,
                    eager,
                });
            }
        }
    }
    list
}

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

macro_rules! experiment {
    ($check:ident,$bench:ident,$f:ty,$plan:ty,$bits:literal) => {
        fn $check() {
            let mut state = 0x5ab1_c6e4_71f0_b265;
            for k in [0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 12, 15] {
                let base = AdditiveNtt::<$f>::cantor(k, <$f>::ZERO).unwrap();
                let input = (0..1 << k)
                    .map(|_| {
                        let val = u128::from(next(&mut state)) << 64 | u128::from(next(&mut state));
                        <$f>::from_bits(val as _).unwrap()
                    })
                    .collect::<Vec<_>>();
                let mut expected = input.clone();
                base.forward(&mut expected).unwrap();
                let mut reference = input.clone();
                <$plan>::new(k).forward(&mut reference);
                assert!(reference == expected);
                for s in choices(0) {
                    let plan = <$plan>::with(k, s);
                    let assert_result = |v: &[$f]| {
                        assert!(
                            v == expected,
                            "bits={} k={} s={:?} first={:?}",
                            $bits,
                            k,
                            s,
                            v.iter().zip(&expected).position(|(a, b)| a != b)
                        );
                    };
                    let mut data = input.clone();
                    plan.forward(&mut data);
                    assert_result(&data);
                    if k >= 2 {
                        data.copy_from_slice(&input);
                        plan.pair(&mut data, 0, k);
                        let stride = 1 << (k - 2);
                        for (i, b) in data.chunks_exact_mut(stride).enumerate() {
                            plan.finish(b, i * stride);
                        }
                        assert_result(&data);
                    }
                    if k >= 6 {
                        data.copy_from_slice(&input);
                        let h = 1 << (k - 2);
                        let mut q = data.chunks_exact_mut(h);
                        let [a, b, c, d] = core::array::from_fn(|_| q.next().unwrap());
                        plan.stripe([a, b, c, d], 0);
                        for (j, chunk) in data.chunks_exact_mut(h).enumerate() {
                            let mut q = chunk.chunks_exact_mut(h / 4);
                            plan.stripe(core::array::from_fn(|_| q.next().unwrap()), j);
                            for (i, b) in chunk.chunks_exact_mut(h / 4).enumerate() {
                                plan.finish(b, j * h + i * h / 4);
                            }
                        }
                        assert_result(&data);
                    }
                }
            }
        }

        fn $bench(k: usize, phase: usize, rounds: usize, reverse: bool) {
            let mut state = 0x56fa_7ff0_f57c_91dd;
            let source = (0..1 << k)
                .map(|i| {
                    let val = match i {
                        0 => 0,
                        1 => u128::MAX,
                        2..=129 => 1u128 << (i - 2),
                        _ => u128::from(next(&mut state)) << 64 | u128::from(next(&mut state)),
                    };
                    <$f>::from_bits(val as _).unwrap()
                })
                .collect::<Vec<_>>();
            let domain = AdditiveNtt::<$f>::cantor(k, <$f>::ZERO).unwrap();
            let start = Instant::now();
            let base = domain.prepare_radix4();
            let base_setup = start.elapsed().as_nanos();
            let mut expected = source.clone();
            domain.forward(&mut expected).unwrap();
            let mut values = source.clone();
            let mut list = choices(phase);
            if let Ok(selected) = std::env::var("PMULL_CASES") {
                list.retain(|s| {
                    let id = format!(
                        "{}-{}-{}-{}-{}-{}",
                        $bits, s.method, s.radix, s.tile, s.unroll, s.eager as u8
                    );
                    selected.split(',').any(|x| x == id)
                });
                assert!(!list.is_empty());
            }
            if reverse {
                list.reverse();
            }
            for s in list {
                let start = Instant::now();
                let plan = <$plan>::with(k, s);
                let setup = start.elapsed().as_nanos();
                values.copy_from_slice(&source);
                plan.forward(&mut values);
                assert!(values == expected, "{:?}", s);
                let mut call = |candidate: bool| {
                    values.copy_from_slice(&source);
                    let start = Instant::now();
                    if candidate {
                        plan.forward(black_box(&mut values));
                    } else {
                        base.forward(black_box(&mut values)).unwrap();
                    }
                    black_box(&values);
                    let elapsed = start.elapsed().as_nanos();
                    assert!(values == expected);
                    elapsed
                };
                for i in 0..rounds {
                    let first = reverse ^ (i & 1 == 1);
                    let a = call(first);
                    let b = call(!first);
                    let (baseline, candidate) = if first { (b, a) } else { (a, b) };
                    println!(
                        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                        $bits,
                        k,
                        s.method,
                        s.radix,
                        s.tile,
                        s.unroll,
                        s.eager as u8,
                        i,
                        reverse as u8,
                        first as u8,
                        plan.bytes(),
                        setup,
                        baseline,
                        candidate,
                        base_setup
                    );
                }
            }
        }
    };
}

experiment!(check64, bench64, Binary64, Plan64, 64);
experiment!(check128, bench128, Binary128, Plan128, 128);

/// Runs forward comparisons for both fields.
pub(super) fn run() {
    let args = std::env::args()
        .skip(1)
        .map(|x| x.parse::<usize>().unwrap())
        .collect::<Vec<_>>();
    if args.is_empty() {
        check64();
        check128();
        eprintln!("Verified both PMULL implementations");
        return;
    }
    let [k, phase, rounds, rev] = args[..] else {
        panic!("log_n phase rounds reverse")
    };
    println!(
        "bits\tlog_n\tmethod\tradix\ttile\tunroll\teager\tsample\trev\tfirst\tbytes\tsetup_ns\tbaseline_ns\tcandidate_ns\tbase_setup_ns"
    );
    if rev == 0 {
        bench64(k, phase, rounds, false);
        bench128(k, phase, rounds, false);
    } else {
        bench128(k, phase, rounds, true);
        bench64(k, phase, rounds, true);
    }
}

#[test]
fn agreement() {
    check64();
    check128();
}
