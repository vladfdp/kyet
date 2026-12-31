//! Matched forward and inverse timings for one full 2^20-point Cantor transform.
//!
//! Build separately with and without the parallel feature. `--reverse` mirrors
//! the measurement order. `--check` only evaluates one test vector per shape.

#[path = "million/binius.rs"]
mod binius;

use std::{collections::BTreeSet, hint::black_box, time::Instant};

use kyet_field::{Binary64, Binary128, BinaryField, Field};
use kyet_polynomial::AdditiveNtt;
use p3_binary_dft::{AdditiveNtt as _, BasisNtt, ButterflyField, LchNtt};
use p3_binary_field::{Ghash128, Poly64, TowerLevel};
use p3_matrix::dense::RowMajorMatrix;

const LOG: usize = 20;
const N: usize = 1 << LOG;

struct Options {
    workers: Vec<usize>,
    bits: Vec<usize>,
    profile: String,
    rounds: usize,
    reverse: bool,
    inverse: Vec<bool>,
    cuts: Vec<usize>,
    shares: Vec<usize>,
    leaders: Option<BTreeSet<String>>,
    reference: bool,
    check: bool,
}

impl Options {
    fn parse() -> Self {
        let list = |value: String| {
            let mut items: Vec<usize> = value.split(',').map(|s| s.parse().unwrap()).collect();
            items.sort_unstable();
            items.dedup();
            items
        };
        let mut opt = Self {
            workers: if cfg!(feature = "parallel") {
                vec![2, 4, 8]
            } else {
                vec![1]
            },
            bits: vec![64, 128],
            profile: "standalone".into(),
            rounds: 8,
            reverse: false,
            inverse: vec![false, true],
            cuts: vec![10, 12],
            shares: vec![],
            leaders: None,
            reference: false,
            check: false,
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = || args.next().expect("missing argument");
            match arg.as_str() {
                "--workers" => opt.workers = list(value()),
                "--bits" => opt.bits = list(value()),
                "--profile" => opt.profile = value(),
                "--reverse" => opt.reverse = true,
                "--check" => opt.check = true,
                "--reference" => opt.reference = true,
                "--forward" => opt.inverse = vec![false],
                "--inverse" => opt.inverse = vec![true],
                "--rounds" => opt.rounds = value().parse().unwrap(),
                "--cuts" => opt.cuts = list(value()),
                "--shares" => opt.shares = list(value()),
                "--leaders" => {
                    let contents = std::fs::read_to_string(value()).unwrap();
                    opt.leaders = Some(contents.lines().map(str::to_owned).collect());
                }
                _ => panic!("unknown option {arg}"),
            }
        }
        assert!(opt.workers.iter().all(|&w| if cfg!(feature = "parallel") {
            (2..=8).contains(&w)
        } else {
            w == 1
        }));
        assert!(opt.bits.iter().all(|b| [64, 128].contains(b)));
        assert!(opt.cuts.iter().all(|n| (4..=LOG).contains(n)));
        assert!(opt.shares.iter().all(|n| (1..=12).contains(n)));
        assert!(opt.rounds > 0);
        if opt.reverse {
            opt.workers.reverse();
            opt.bits.reverse();
            opt.inverse.reverse();
        }
        opt
    }
}

type Run<'a, F> = Box<dyn FnMut(&[F], &[F]) -> u128 + 'a>;

struct Runner<'a, F> {
    role: &'static str,
    name: String,
    run: Run<'a, F>,
}

impl<'a, F: BinaryField + 'a> Runner<'a, F> {
    fn new<T>(
        role: &'static str,
        name: impl Into<String>,
        prepare: impl Fn(&[F]) -> T + 'a,
        mut transform: impl FnMut(T) -> T + 'a,
        compare: impl Fn(&T, &[F]) -> bool + 'a,
    ) -> Self {
        let name = name.into();
        let label = name.clone();
        let run = Box::new(move |input: &[F], expected: &[F]| {
            let data = prepare(input);
            let start = Instant::now();
            let out = black_box(transform(black_box(data)));
            let elapsed = start.elapsed().as_nanos();
            assert!(compare(&out, expected), "{label} disagrees");
            elapsed
        });
        Self { role, name, run }
    }

    fn local(name: &'static str, mut f: impl FnMut(&mut [F]) + 'a) -> Self {
        Self::new(
            "local",
            name,
            <[F]>::to_vec,
            move |mut v| {
                f(&mut v);
                v
            },
            |v, y| v == y,
        )
    }
}

fn word(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let z = (*seed ^ (*seed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn measure<F: BinaryField>(
    opt: &Options,
    workers: usize,
    inverse: bool,
    plan: &AdditiveNtt<F>,
    decode: impl Fn(u128) -> F,
    runners: &mut [Runner<'_, F>],
) {
    let count = runners.len();
    let mut order: Vec<_> = (0..count).collect();
    let op = if inverse { "inverse" } else { "forward" };
    let last = if opt.check { 0 } else { opt.rounds + 1 };
    for trial in 0..=last {
        // Direction-specific inputs. Build and verify the full output even on warm-ups.
        let mut seed = 0x6a09_e667_f3bc_c909
            ^ (trial as u64).wrapping_mul(0xb347_72ab_a1c6_6193)
            ^ u64::from(inverse);
        let input: Vec<_> = (0..N)
            .map(|_| decode(u128::from(word(&mut seed)) | u128::from(word(&mut seed)) << 64))
            .collect();
        let mut expected = input.clone();
        if inverse {
            plan.inverse(&mut expected)
        } else {
            plan.forward(&mut expected)
        }
        .unwrap();
        for j in (1..count).rev() {
            order.swap(j, word(&mut seed) as usize % (j + 1));
        }
        for pos in 0..count {
            let i = order[if opt.reverse { count - 1 - pos } else { pos }];
            let entry = &mut runners[i];
            let elapsed = (entry.run)(&input, &expected);
            if trial >= 2 {
                println!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    opt.profile,
                    workers,
                    F::DEGREE,
                    op,
                    u8::from(opt.reverse),
                    trial - 1,
                    pos,
                    entry.role,
                    entry.name,
                    elapsed
                );
            }
        }
    }
    eprintln!(
        "{} w={workers} f={} {op} checked {count} runners",
        opt.profile,
        F::DEGREE
    );
}

fn plonky3<'a, F: BinaryField + 'a, P: ButterflyField + Default + 'a>(
    runners: &mut Vec<Runner<'a, F>>,
    basis: &[F],
    inverse: bool,
    convert: impl Fn(F) -> P + Copy + 'a,
) {
    let basis: Vec<_> = basis.iter().copied().map(convert).collect();
    for (i, &v) in basis.iter().enumerate() {
        assert_eq!(P::cantor_basis(i), v);
    }
    let package = move |v: &[F]| RowMajorMatrix::new(v.iter().copied().map(convert).collect(), 1);
    let matches = move |m: &RowMajorMatrix<P>, v: &[F]| {
        m.width == 1 && m.values.iter().copied().eq(v.iter().copied().map(convert))
    };
    let lch = LchNtt::<P>::default();
    let zero = convert(F::ZERO);
    let explicit = BasisNtt::new(&basis, zero);
    runners.push(Runner::new(
        "peer",
        "p3-lch",
        package,
        move |m| {
            if inverse {
                lch.shifted_intt_batch(m, zero)
            } else {
                lch.shifted_ntt_batch(m, zero)
            }
        },
        matches,
    ));
    if !inverse {
        // A zero padding exponent still transforms every coefficient, but
        // enters Plonky3's coset scheduler for the upper stages.
        let lch = LchNtt::<P>::default();
        runners.push(Runner::new(
            "peer",
            "p3-lch-coset",
            package,
            move |m| lch.ntt_batch_padded(m, 0),
            matches,
        ));
    }
    runners.push(Runner::new(
        "peer",
        "p3-basis",
        package,
        move |mut m| {
            if inverse {
                explicit.inverse(&mut m.values)
            } else {
                explicit.forward(&mut m.values)
            }
            m
        },
        matches,
    ));
}

macro_rules! locals {
    ($runners:expr,$plan:expr,$radix:expr,$inverse:expr) => {{
        #[cfg(not(feature = "parallel"))]
        {
            $runners.push(Runner::local("kyet", |v| {
                if $inverse {
                    $plan.inverse(v)
                } else {
                    $plan.forward(v)
                }
                .unwrap()
            }));
            $runners.push(Runner::local("kyet-radix4", |v| {
                if $inverse {
                    $radix.inverse(v)
                } else {
                    $radix.forward(v)
                }
                .unwrap()
            }));
        }
        #[cfg(feature = "parallel")]
        {
            $runners.push(Runner::local("kyet-parallel", |v| {
                if $inverse {
                    $plan.inverse_parallel(v)
                } else {
                    $plan.forward_parallel(v)
                }
                .unwrap()
            }));
            $runners.push(Runner::local("kyet-radix4-parallel", |v| {
                if $inverse {
                    $radix.inverse_parallel(v)
                } else {
                    $radix.forward_parallel(v)
                }
                .unwrap()
            }));
        }
    }};
}

fn binary64(opt: &Options, workers: usize, inverse: bool) {
    let plan = AdditiveNtt::<Binary64>::cantor(LOG, Binary64::ZERO).unwrap();
    let radix = plan.prepare_radix4();
    let mut runners = Vec::new();
    locals!(runners, plan, radix, inverse);
    plonky3(&mut runners, plan.basis(), inverse, |x| {
        Poly64::new(x.to_bits())
    });
    measure(
        opt,
        workers,
        inverse,
        &plan,
        |x| Binary64::from_bits(x as u64).unwrap(),
        &mut runners,
    );
}

fn binary128(opt: &Options, workers: usize, inverse: bool) {
    let plan = AdditiveNtt::<Binary128>::cantor(LOG, Binary128::ZERO).unwrap();
    let radix = plan.prepare_radix4();
    let context = (!inverse || opt.reference).then(|| binius::Contexts::new(plan.basis()));
    let mut runners = Vec::new();
    locals!(runners, plan, radix, inverse);
    plonky3(&mut runners, plan.basis(), inverse, |x| {
        Ghash128::from_repr(x.to_bits())
    });
    if let Some(ctx) = &context {
        ctx.add(opt, workers, inverse, &mut runners);
    }
    measure(
        opt,
        workers,
        inverse,
        &plan,
        |x| Binary128::from_bits(x).unwrap(),
        &mut runners,
    );
}

fn main() {
    let opt = Options::parse();
    if !opt.check {
        println!("profile\tworkers\tbits\tdirection\treverse\tround\tposition\trole\trunner\tns");
    }
    for &workers in &opt.workers {
        let suite = || {
            #[cfg(feature = "parallel")]
            assert_eq!(rayon::current_num_threads(), workers);
            for &bits in &opt.bits {
                for &inverse in &opt.inverse {
                    if bits == 64 {
                        binary64(&opt, workers, inverse)
                    } else {
                        binary128(&opt, workers, inverse)
                    }
                }
            }
        };
        #[cfg(feature = "parallel")]
        rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .unwrap()
            .install(suite);
        #[cfg(not(feature = "parallel"))]
        suite();
    }
}
