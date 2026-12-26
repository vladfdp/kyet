//! Native first-fold baseline and fixture writer for the isolated Metal experiment.

use kyet_field::{Binary64 as B, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use std::{
    env,
    fs::File,
    hint::black_box,
    io::{BufWriter, Write},
    time::Instant,
};

const SEED: u64 = 0xffc7_451a_8e63_019b;

// Match benches/common's SplitMix64 sequence without linking Criterion.
fn next(seed: &mut u64) -> B {
    *seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut x = *seed;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    B::from_bits(x ^ (x >> 31)).unwrap()
}

// This is the Binary64 branch of Table::first_fold, once for each input ID.
fn fold(inputs: &[Mle<B>], r: Q) -> Vec<Mle<Q>> {
    inputs
        .iter()
        .map(|column| column.fold_ext(r).unwrap())
        .collect()
}

fn main() -> std::io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [path, n, k, samples, warmup] = args.as_slice() else {
        panic!("usage: fold FIXTURE VARIABLES COLUMNS SAMPLES WARMUP")
    };
    let n: usize = n.parse().unwrap();
    let k: usize = k.parse().unwrap();
    let samples: usize = samples.parse().unwrap();
    let warmup: usize = warmup.parse().unwrap();
    assert!((1..=18).contains(&n) && (1..=10).contains(&k));
    let mut seed = SEED;
    let mut inputs: Vec<_> = (0..k)
        .map(|_| Mle::from_evaluations((0..1 << n).map(|_| next(&mut seed)).collect()).unwrap())
        .collect();
    let mut r = Q::new(next(&mut seed), next(&mut seed));
    if n == 2 {
        // Independent reduction vector, additionally checking adjacent-pair order.
        let high = 1 << 63;
        inputs[0] =
            Mle::from_evaluations([0, high, 1, 3].map(|x| B::from_bits(x).unwrap()).to_vec())
                .unwrap();
        r = Q::new(B::from_bits(2).unwrap(), B::from_bits(high).unwrap());
    }
    let expected = fold(&inputs, r);
    if n == 2 {
        let q = |a, b| Q::new(B::from_bits(a).unwrap(), B::from_bits(b).unwrap());
        assert_eq!(
            expected[0].evaluations(),
            &[q(0x1b, 0xc00000000000005a), q(5, 0x1b)]
        );
    }

    if samples == 0 {
        // Private fixture, all words little-endian. No assumptions on Rust struct layout.
        let mut file = BufWriter::new(File::create(path)?);
        let mut write = |x: B| file.write_all(&x.to_bits().to_le_bytes());
        let (r0, r1) = r.into_components();
        write(r0)?;
        write(r1)?;
        for column in &inputs {
            for &x in column.evaluations() {
                write(x)?;
            }
        }
        for column in &expected {
            for &x in column.evaluations() {
                let (a, b) = x.into_components();
                write(a)?;
                write(b)?;
            }
        }
        return file.flush();
    }
    for i in 0..warmup + samples {
        let start = Instant::now();
        let actual = black_box(fold(black_box(&inputs), black_box(r)));
        let ns = start.elapsed().as_nanos();
        assert_eq!(actual, expected);
        if i >= warmup {
            println!("cpu\t{}\t{ns}\t\t\t\t\t\t", i - warmup);
        }
    }
    Ok(())
}
