//! Test multi-output affine matrices and shifted subfield Fourier decompositions.
//!
//! See `reports/additive-ntt/split.md` for the protocol and map derivations.

#[cfg(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon",
))]
#[path = "ntt_split/plan.rs"]
mod plan;

use kyet_field::{Binary64, Binary128, BinaryField};
use kyet_polynomial::AdditiveNtt;
use std::{hint::black_box, time::Instant};

fn words() -> impl Iterator<Item = u128> {
    let mut x = 0x7bfd_dc4e_05c7_abb8_u64;
    let mut sample = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    std::iter::from_fn(move || Some((u128::from(sample()) << 64) | u128::from(sample())))
}

struct Case<F> {
    plan: AdditiveNtt<F>,
    input: Vec<F>,
    expected: Vec<F>,
    rounds: usize,
    reverse: bool,
}

impl<F: BinaryField> Case<F> {
    fn new(plan: AdditiveNtt<F>, sample: impl Fn(u128) -> F, rounds: usize, reverse: bool) -> Self {
        let input: Vec<_> = words().take(plan.size()).map(sample).collect();
        let mut expected = input.clone();
        plan.forward(&mut expected).unwrap();
        Self {
            plan,
            input,
            expected,
            rounds,
            reverse,
        }
    }

    fn measure(&self, label: &str, bytes: usize, setup: u128, mut candidate: impl FnMut(&mut [F])) {
        let n = self.input.len();
        let mut data = self.input.clone();
        let mut timings = [0; 2];
        let count = (4096 / n).max(1);
        candidate(&mut data);
        assert_eq!(data, self.expected, "{} m={}", label, n.ilog2());
        for round in 0..self.rounds {
            let swap = usize::from(self.reverse) ^ (round & 1);
            for j in 0..2 {
                let k = j ^ swap;
                // Reset outside every measured transform. Aggregate the timer readings.
                let mut total = 0;
                for _ in 0..count {
                    data.copy_from_slice(&self.input);
                    let begin = Instant::now();
                    if k == 1 {
                        candidate(black_box(&mut data));
                    } else {
                        self.plan.forward(black_box(&mut data)).unwrap();
                    }
                    total += begin.elapsed().as_nanos();
                    assert_eq!(data, self.expected);
                }
                timings[k] = total / count as u128;
            }
            println!(
                "{}\t{}\t{}\t{label}\t{bytes}\t{setup}\t{round}\t{swap}\t{}\t{}",
                F::DEGREE,
                n,
                usize::from(!self.plan.shift().is_zero()),
                timings[0],
                timings[1]
            );
        }
    }
}

#[cfg(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon",
))]
fn matrix(m: usize, rounds: usize, reverse: bool, sweep: bool) {
    use plan::{DIFFERENCE, EXPANDED, Full64, Full128, Plan64, Plan128, SHARED, STAGED};
    macro_rules! field {
        ($f:ty,$plan:ty,$short:ty) => {{
            for s in [0, 0x3f69_9b6b_5095_0041_6ab0_d75a_9079_a44d_u128] {
                let f = |v: u128| <$f>::from_bits(v as _).unwrap();
                let shift = f(s);
                let case = Case::new(
                    AdditiveNtt::<$f>::cantor(m, shift).unwrap(),
                    f,
                    rounds,
                    reverse,
                );
                let mut baseline = <$plan>::new(m, shift);
                let mut copy = case.input.clone();
                baseline.forward(&mut copy);
                assert_eq!(copy, case.expected);
                for width in [1, 8] {
                    if rounds == 0 && m <= 11 {
                        let mut reference = case.input.repeat(width);
                        let mut actual = reference.clone();
                        case.plan.forward_batch(&mut reference, width).unwrap();
                        let mut compact = <$short>::new(m, shift);
                        compact.forward_batch(&mut actual, width);
                        assert_eq!(actual, reference);
                        baseline.forward_batch(&mut actual, width);
                        case.plan.forward_batch(&mut reference, width).unwrap();
                        assert_eq!(actual, reference);
                    }
                }
                let mut modes = [SHARED, EXPANDED, STAGED, DIFFERENCE];
                let mut tiles = vec![12];
                if sweep {
                    tiles.extend([4, 8, 10, 14, 24]);
                }
                if reverse {
                    modes.reverse();
                    tiles.reverse();
                }
                for &tile in &tiles {
                    let time = Instant::now();
                    let mut p = <$short>::configured(m, shift, SHARED, tile);
                    let ns = time.elapsed().as_nanos();
                    if tile == 12 {
                        case.measure("compact", p.bytes(), ns, |v| p.forward(v));
                    }
                    if sweep {
                        macro_rules! compact {
                            ($u:literal) => {
                                case.measure(
                                    &format!("compact-{tile}-{}", $u),
                                    p.bytes(),
                                    ns,
                                    |v| p.run::<SHARED, $u>(v),
                                )
                            };
                        }
                        compact!(2);
                        compact!(4);
                        compact!(8);
                    }
                }
                for mode in modes {
                    for &tile in &tiles {
                        let time = Instant::now();
                        let p = <$plan>::configured(m, shift, mode, tile);
                        let ns = time.elapsed().as_nanos();
                        let name = ["shared", "expanded", "staged", "difference"][mode];
                        macro_rules! measure {
                            ($id:ident,$u:literal) => {
                                case.measure(&format!("{name}-{tile}-{}", $u), p.bytes(), ns, |v| {
                                    p.run::<$id, $u>(v)
                                })
                            };
                        }
                        macro_rules! run {
                            ($u:literal) => {
                                match mode {
                                    SHARED => measure!(SHARED, $u),
                                    EXPANDED => measure!(EXPANDED, $u),
                                    STAGED => measure!(STAGED, $u),
                                    DIFFERENCE => measure!(DIFFERENCE, $u),
                                    _ => unreachable!(),
                                }
                            };
                        }
                        run!(4);
                        if sweep {
                            run!(2);
                            run!(8);
                        }
                    }
                }
            }
        }};
    }
    field!(Binary64, Full64, Plan64);
    field!(Binary128, Full128, Plan128);
}

#[path = "ntt_split/cyclic.rs"]
mod cyclic;

fn multipoint(m: usize, rounds: usize, reverse: bool) {
    use cyclic::{Hybrid, Method};
    macro_rules! evaluate {
        ($f:ty,$to_word:expr) => {{
            for s in [0, 0x3f69_9b6b_5095_0041_6ab0_d75a_9079_a44d_u128] {
                let f = |v: u128| <$f>::from_bits(v as _).unwrap();
                let shift = f(s);
                let case = Case::new(
                    AdditiveNtt::<$f>::cantor(m, shift).unwrap(),
                    f,
                    rounds,
                    reverse,
                );
                let mut plans = vec![
                    ("direct", Method::Direct, 1),
                    ("rader", Method::Rader, 4),
                    ("circular", Method::Cyclic, 1),
                    ("circular", Method::Cyclic, 4),
                    ("circular", Method::Cyclic, 8),
                    ("circular", Method::Cyclic, 16),
                ];
                let mut sizes = vec![2, 4, 8, 16];
                if reverse {
                    plans.reverse();
                    sizes.reverse();
                }
                for d in sizes {
                    if d > m || (m > 14 && d < 8) {
                        continue;
                    }
                    for &(kind, method, cut) in &plans {
                        let time = Instant::now();
                        let mut p = Hybrid::new(case.plan.basis(), shift, d, method, cut, $to_word);
                        let ns = time.elapsed().as_nanos();
                        case.measure(&format!("{kind}-{d}-{cut}"), p.bytes(), ns, |v| {
                            p.forward(v)
                        });
                    }
                }
            }
        }};
    }
    evaluate!(Binary64, |x: Binary64| u128::from(x.to_bits()));
    evaluate!(Binary128, Binary128::to_bits);
}

#[test]
fn additive_order_after_cyclic_transforms() {
    for m in 2..=10 {
        multipoint(m, 0, false);
    }
    multipoint(16, 0, false);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let kind = args.next().unwrap_or_else(|| "matrix".to_owned());
    let rounds = args.next().map(|x| x.parse().unwrap()).unwrap_or(9);
    let reverse = args.next().as_deref() == Some("reverse");
    let mut sizes = args
        .map(|x| x.parse::<usize>().unwrap())
        .collect::<Vec<_>>();
    if sizes.is_empty() {
        sizes = vec![8, 12, 16, 20];
    }
    if reverse {
        sizes.reverse();
    }
    println!(
        "bits\tpoints\tshifted\tmethod\tbytes\tsetup_ns\tround\tcandidate_first\tkyet_ns\tcandidate_ns"
    );
    for m in sizes {
        match kind.as_str() {
            #[cfg(all(
                target_arch = "aarch64",
                target_vendor = "apple",
                target_feature = "aes",
                target_feature = "neon"
            ))]
            "matrix" | "sweep" => matrix(m, rounds, reverse, kind == "sweep"),
            "cyclic" => multipoint(m, rounds, reverse),
            _ => panic!("unsupported experiment on this host"),
        }
    }
}

#[cfg(all(
    test,
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon"
))]
#[test]
fn block_matrices_agree() {
    for m in 0..=13 {
        matrix(m, 0, false, true);
    }
}
