//! Paired production and experimental tower transforms on Apple Silicon.

#[allow(dead_code)]
#[path = "../../../crates/polynomial/examples/ntt_subfield/kernel.rs"]
mod kernel;
use kernel::{Plan64, Plan128};
use kyet_field::{Binary64, Binary128, Field, Tower64, Tower128};
use kyet_polynomial::AdditiveNtt;
use std::{hint::black_box, time::Instant};

fn measure<T: Field>(
    input: &[T],
    expected: &[T],
    count: usize,
    mut operation: impl FnMut(&mut [T]),
) -> u128 {
    let mut values = input.to_vec();
    let start = Instant::now();
    for _ in 0..count {
        operation(black_box(&mut values));
    }
    black_box(&values);
    let elapsed = start.elapsed().as_nanos();
    assert!(values == expected);
    elapsed
}

fn reference<T: Field>(input: &[T], count: usize, mut operation: impl FnMut(&mut [T])) -> Vec<T> {
    let mut values = input.to_vec();
    for _ in 0..count {
        operation(&mut values);
    }
    values
}

fn run(bits: usize, m: usize, pass: usize) {
    let n = 1 << m;
    let reps = 131_072 / n;
    let cold = 128;
    let mut seed = 0x65ab_3814_8a85_b845_412e_d3f0_c6bf_b031_u128;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    macro_rules! field {
        ($binary:ty,$tower:ty,$experimental:ty) => {{
            let input = (0..n)
                .map(|_| <$tower>::from_bits(next() as _).unwrap())
                .collect::<Vec<_>>();
            let fresh = || AdditiveNtt::<$binary>::cantor(black_box(m), <$binary>::ZERO).unwrap();
            let base = fresh();
            let mut probe = <$experimental>::new(m, <$binary>::ZERO);
            let plan = base.prepare_tower_bytes().unwrap();
            let mut scratch = vec![<$binary>::ZERO; n];

            let forward = reference(&input, reps, |v| {
                base.forward_tower(v, &mut scratch).unwrap()
            });
            let inverse = reference(&input, reps, |v| {
                base.inverse_tower(v, &mut scratch).unwrap()
            });
            let single = reference(&input, cold, |v| {
                base.forward_tower(v, &mut scratch).unwrap()
            });
            let once = reference(&input, 1, |v| base.forward_tower(v, &mut scratch).unwrap());
            let mut check = input.clone();
            probe.forward_tower(&mut check);
            assert_eq!(check, once);
            check.copy_from_slice(&input);
            plan.forward(&mut check).unwrap();
            assert_eq!(check, once);
            plan.inverse(&mut check).unwrap();
            assert_eq!(check, input);

            // Each of the eight operations occupies every position twice
            // per pass. Reverse order in the second pass.
            for sample in 0..16 {
                let mut times = [0; 8];
                for i in 0..8 {
                    let j = if pass == 0 {
                        (sample + i) % 8
                    } else {
                        (sample + 7 - i) % 8
                    };
                    times[j] = match j {
                        0 => measure(&input, &forward, reps, |v| {
                            base.forward_tower(v, &mut scratch).unwrap()
                        }),
                        1 => measure(&input, &forward, reps, |v| probe.forward_tower(v)),
                        2 => measure(&input, &forward, reps, |v| plan.forward(v).unwrap()),
                        3 => measure(&input, &inverse, reps, |v| {
                            base.inverse_tower(v, &mut scratch).unwrap()
                        }),
                        4 => measure(&input, &inverse, reps, |v| plan.inverse(v).unwrap()),
                        5 => {
                            let start = Instant::now();
                            for _ in 0..cold {
                                drop(black_box(black_box(&base).prepare_tower_bytes().unwrap()));
                            }
                            start.elapsed().as_nanos()
                        }
                        6 => measure(&input, &single, cold, |v| {
                            let b = fresh();
                            let mut tmp = vec![<$binary>::ZERO; b.size()];
                            b.forward_tower(v, &mut tmp).unwrap();
                        }),
                        7 => measure(&input, &single, cold, |v| {
                            let b = fresh();
                            let p = b.prepare_tower_bytes().unwrap();
                            p.forward(v).unwrap();
                        }),
                        _ => unreachable!(),
                    };
                }
                print!("{bits}\t{m}\t{pass}\t{sample}\t{reps}\t{cold}");
                for time in times {
                    print!("\t{time}");
                }
                println!();
            }
        }};
    }
    match bits {
        64 => field!(Binary64, Tower64, Plan64),
        128 => field!(Binary128, Tower128, Plan128),
        _ => unreachable!(),
    }
}

fn main() {
    println!(
        "bits\tlog_n\tpass\tsample\trepeats\tcold_repeats\tmapped\texperimental\tprepared\tmapped_inv\tprepared_inv\tprepare\tmapped_once\tprepared_once"
    );
    let cases = if std::env::var("MAX_LOG").as_deref() == Ok("9") {
        16
    } else {
        14
    };
    for pass in 0..2 {
        for i in 0..cases {
            let k = if pass == 0 { i } else { cases - 1 - i };
            run(if k % 2 == 0 { 64 } else { 128 }, 2 + k / 2, pass);
        }
    }
}
