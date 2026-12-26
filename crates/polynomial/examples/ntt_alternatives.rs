//! Alternative additive transform algorithms and differential benchmarks.
#![forbid(unsafe_code)]
#[path = "ntt_alternatives/boolean.rs"]
mod boolean;
#[path = "ntt_alternatives/prefix.rs"]
mod prefix;
#[path = "ntt_alternatives/taylor.rs"]
mod taylor;
use boolean::Boolean;
use kyet_field::{Binary64, Binary128, BinaryField};
use kyet_polynomial::AdditiveNtt;
use prefix::{Contract, Prefix};
use taylor::Taylor;

use std::{hint::black_box, time::Instant};

#[derive(Clone, Copy)]
struct Campaign {
    rounds: usize,
    reverse: bool,
    log_n: usize,
    affine: bool,
}

/// Independent SplitMix64 words for the low and high halves.
fn next(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

impl Campaign {
    fn record<F: BinaryField>(
        &self,
        layout: &str,
        count: usize,
        op: &str,
        method: &str,
        times: &[u128],
    ) {
        print!(
            "{}\t{layout}\t{}\t{}\t{count}\t{op}\t{method}",
            F::DEGREE,
            usize::from(self.affine),
            self.log_n
        );
        for ns in times {
            print!("\t{ns}");
        }
        println!();
    }

    #[allow(clippy::too_many_arguments)]
    fn measure<F: BinaryField>(
        &self,
        layout: &str,
        count: usize,
        op: &str,
        input: &[F],
        expected: &[F],
        names: &[&str],
        apply: impl Fn(usize, &mut [F]),
    ) {
        let repeats = 65536usize.div_ceil(self.log_n * input.len());
        let mut work = input.repeat(repeats);
        let mut results = vec![Vec::with_capacity(self.rounds); names.len()];
        for pass in 0..=self.rounds {
            for j in 0..names.len() {
                let k = (pass + j) % names.len();
                let k = if self.reverse { names.len() - 1 - k } else { k };
                for x in work.chunks_exact_mut(input.len()) {
                    x.copy_from_slice(input);
                }
                let start = Instant::now();
                for x in black_box(&mut work).chunks_exact_mut(input.len()) {
                    apply(k, x);
                }
                black_box(&work);
                let elapsed = start.elapsed().as_nanos() / repeats as u128;
                for x in work.chunks_exact(input.len()) {
                    assert!(
                        x[..expected.len()] == *expected,
                        "{layout} {op} {} mismatch, m={} count={count}",
                        names[k],
                        self.log_n
                    );
                }
                if pass != 0 {
                    results[k].push(elapsed.max(1));
                }
            }
        }
        for (&method, times) in names.iter().zip(results) {
            self.record::<F>(layout, count, op, method, &times);
        }
    }

    fn setup<F: BinaryField, T>(
        &self,
        layout: &str,
        count: usize,
        name: &str,
        build: impl Fn() -> T,
    ) {
        drop(black_box(build()));
        let mut times = Vec::new();
        for _ in 0..self.rounds {
            let start = Instant::now();
            drop(black_box(build()));
            times.push(start.elapsed().as_nanos().max(1));
        }
        self.record::<F>(layout, count, "setup", name, &times);
    }

    fn dense<F: BinaryField>(&self, plan: &AdditiveNtt<F>, z: &Boolean<F>, data: &[F]) {
        let n = plan.size();
        let m = self.log_n;
        let mut expected = data.to_vec();
        plan.forward(&mut expected).unwrap();
        let controls = ["ordinary", "pairs", "packed", "group4", "whole"];
        let methods = if m > 16 { &controls[..3] } else { &controls };
        self.measure(
            "cantor",
            n,
            "forward",
            data,
            &expected,
            methods,
            |mode, x| match mode {
                0 => plan.forward(x).unwrap(),
                1 => z.forward(x),
                2 => z.packed::<false>(x, 1),
                3 => z.grouped::<false>(x, 4),
                _ => z.grouped::<false>(x, m),
            },
        );
        self.measure(
            "cantor",
            n,
            "inverse",
            &expected,
            data,
            methods,
            |mode, x| match mode {
                0 => plan.inverse(x).unwrap(),
                1 => z.inverse(x),
                2 => z.packed::<true>(x, 1),
                3 => z.grouped::<true>(x, 4),
                _ => z.grouped::<true>(x, m),
            },
        );
        if m <= 16 {
            let batch = data.repeat(8);
            let mut expected = batch.clone();
            plan.forward_batch(&mut expected, 8).unwrap();
            self.measure(
                "cantor",
                n,
                "batch8",
                &batch,
                &expected,
                &methods[..3],
                |mode, x| match mode {
                    0 => plan.forward_batch(x, 8).unwrap(),
                    1 => z.forward_batch(x, 8),
                    _ => z.packed::<false>(x, 8),
                },
            );
        }
    }

    fn monomial<F: BinaryField>(&self, layout: &str, plan: &AdditiveNtt<F>, data: &[F]) {
        let n = plan.size();
        let t = Taylor::new(plan, false);
        let compact = Taylor::new(plan, true);
        self.setup::<F, _>(layout, n, "powers", || Taylor::new(black_box(plan), false));
        self.setup::<F, _>(layout, n, "compact", || Taylor::new(black_box(plan), true));
        self.setup::<F, _>(layout, n, "domain", || {
            AdditiveNtt::new(black_box(plan.basis()), plan.shift()).unwrap()
        });
        let methods = ["ordinary", "taylor", "fused", "compact", "triple"];
        let forward = |mode: usize, x: &mut [F]| match mode {
            0 => plan.monomial_to_novel(x).unwrap(),
            1 => t.convert::<false, 1>(x),
            2 => t.convert::<false, 2>(x),
            3 => compact.convert::<false, 2>(x),
            _ => t.convert::<false, 3>(x),
        };
        let inverse = |mode: usize, x: &mut [F]| match mode {
            0 => plan.novel_to_monomial(x).unwrap(),
            1 => t.convert::<true, 1>(x),
            2 => t.convert::<true, 2>(x),
            3 => compact.convert::<true, 2>(x),
            _ => t.convert::<true, 3>(x),
        };
        let mut expected = data.to_vec();
        plan.monomial_to_novel(&mut expected).unwrap();
        self.measure(
            layout,
            n,
            "from_monomial",
            data,
            &expected,
            &methods,
            forward,
        );
        self.measure(layout, n, "to_monomial", &expected, data, &methods, inverse);
        plan.forward(&mut expected).unwrap();
        self.measure(
            layout,
            n,
            "evaluate",
            data,
            &expected,
            &methods,
            |mode, x| {
                forward(mode, x);
                plan.forward(x).unwrap();
            },
        );
        self.measure(
            layout,
            n,
            "interpolate",
            &expected,
            data,
            &methods,
            |mode, x| {
                plan.inverse(x).unwrap();
                inverse(mode, x);
            },
        );
    }

    fn prefix<F: BinaryField>(&self, plan: &AdditiveNtt<F>, data: &[F], k: usize) {
        let path = Prefix::new(plan, k);
        let weight = Contract::new(plan, k);
        self.setup::<F, _>("cantor", k, "boundary", || Prefix::new(black_box(plan), k));
        self.setup::<F, _>("cantor", k, "contract", || {
            Contract::new(black_box(plan), k)
        });
        let mut full = data.to_vec();
        plan.forward(&mut full).unwrap();
        self.measure(
            "cantor",
            k,
            "dense_prefix",
            data,
            &full[..k],
            &["ordinary", "boundary", "contract"],
            |mode, x| match mode {
                0 => plan.forward(x).unwrap(),
                1 => path.discard_suffix(x),
                _ => weight.discard_suffix(x),
            },
        );
        full[k..].copy_from_slice(&data[k..]);
        let peers = ["boundary", "contract"];
        self.measure(
            "cantor",
            k,
            "retain",
            data,
            &full,
            &peers,
            |mode, x| match mode {
                0 => path.apply::<false>(x),
                _ => weight.apply::<false>(x),
            },
        );
        self.measure(
            "cantor",
            k,
            "recover",
            &full,
            data,
            &peers,
            |mode, x| match mode {
                0 => path.apply::<true>(x),
                _ => weight.apply::<true>(x),
            },
        );
        // A short polynomial never needs a larger plan than the smallest
        // dyadic space containing all requested points.
        let width = k.next_power_of_two();
        let m = width.ilog2() as usize;
        let local = AdditiveNtt::new(&plan.basis()[..m], plan.shift()).unwrap();
        let path = Prefix::new(&local, k);
        let mut padded = data[..width].to_vec();
        full.truncate(width);
        padded[k..].fill(F::ZERO);
        full.copy_from_slice(&padded);
        local.forward(&mut full).unwrap();
        self.measure(
            "cantor",
            k,
            "short",
            &padded,
            &full[..k],
            &["ordinary", "explicit", "virtual"],
            |mode, x| match mode {
                0 => local.forward(x).unwrap(),
                1 => path.apply::<false>(x),
                _ => path.apply::<false>(&mut x[..k]),
            },
        );
        full[k..].fill(F::ZERO);
        self.measure(
            "cantor",
            k,
            "short_inverse",
            &full,
            &padded,
            &["explicit", "virtual"],
            |mode, x| match mode {
                0 => path.apply::<true>(x),
                _ => path.apply::<true>(&mut x[..k]),
            },
        );
    }

    fn run<F: BinaryField>(
        &self,
        basis: &[F],
        word: impl Fn(u128) -> F,
        ctor: impl Fn(usize, F) -> Boolean<F>,
    ) {
        let m = self.log_n;
        let n = 1 << m;
        let shift = if self.affine {
            word(0x7a23_f09a_3391_ef53_ef28_23e2_24c5_b348)
        } else {
            F::ZERO
        };
        let plan = AdditiveNtt::new(&basis[..m], shift).unwrap();
        let mut seed = 0xffc7_451a_8e63_019bu64;
        let input = (0..n)
            .map(|_| word(next(&mut seed) as u128 | (next(&mut seed) as u128) << 64))
            .collect::<Vec<_>>();
        self.setup::<F, _>("cantor", n, "boolean", || ctor(m, black_box(shift)));
        self.dense(&plan, &ctor(m, shift), &input);
        if self.affine {
            let bits = (0..m).map(|i| word(1 << i)).collect::<Vec<_>>();
            let other = AdditiveNtt::new(&bits, shift).unwrap();
            self.monomial("bits", &other, &input);
            if m <= 16 {
                self.monomial("cantor", &plan, &input);
                let scale = word(0x3945_867a_b1fd_a2c0_ea26_333e_bcdc_879b);
                let scaled = bits.iter().map(|&x| x * scale).collect::<Vec<_>>();
                self.monomial("scaled", &AdditiveNtt::new(&scaled, shift).unwrap(), &input);
            }
        }
        if m <= 16 {
            let cuts = [n / 64 + 3, n / 16, n / 2 + 1, 3 * n / 4 - 17, n - 1];
            for index in 0..cuts.len() {
                let i = if self.reverse {
                    cuts.len() - 1 - index
                } else {
                    index
                };
                self.prefix(&plan, &input, cuts[i]);
            }
        } else {
            self.prefix(&plan, &input, n / 64 + 3);
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let reverse = args.iter().any(|a| a == "--reverse");
    let rounds = if args.iter().any(|a| a == "--pilot") {
        1
    } else {
        11
    };
    print!("bits\tdomain\taffine\tlog_n\tcount\toperation\tmethod");
    for i in 1..=rounds {
        print!("\tns_{i}");
    }
    println!();
    let mut cases = Vec::new();
    for bits in [64, 128] {
        for m in [12, 16, 20] {
            for affine in [false, true] {
                cases.push((bits, m, affine));
            }
        }
    }
    if reverse {
        cases.reverse();
    }
    for (bits, log_n, affine) in cases {
        let campaign = Campaign {
            rounds,
            reverse,
            log_n,
            affine,
        };
        if bits == 64 {
            campaign.run(
                &Binary64::CANTOR_BASIS,
                |x| Binary64::from_bits(x as u64).unwrap(),
                Boolean::<Binary64>::new,
            );
        } else {
            campaign.run(
                &Binary128::CANTOR_BASIS,
                |x| Binary128::from_bits(x).unwrap(),
                Boolean::<Binary128>::new,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyet_field::Field;
    fn check_boolean<F: BinaryField>(
        plan: &AdditiveNtt<F>,
        boolean: &Boolean<F>,
        word: impl Fn(usize) -> F,
    ) {
        let n = plan.size();
        let data = (0..n).map(&word).collect::<Vec<_>>();
        let mut expected = data.clone();
        plan.forward(&mut expected).unwrap();
        for group in [2, 3, 4, 8, usize::MAX] {
            let mut work = data.clone();
            boolean.grouped::<false>(&mut work, group);
            assert_eq!(work, expected);
            boolean.grouped::<true>(&mut work, group);
            assert_eq!(work, data);
        }
        let mut work = data.clone();
        boolean.forward(&mut work);
        assert_eq!(work, expected);
        boolean.inverse(&mut work);
        assert_eq!(work, data);
        boolean.packed::<false>(&mut work, 1);
        assert_eq!(work, expected);
        boolean.packed::<true>(&mut work, 1);
        assert_eq!(work, data);
        for width in [3, 8] {
            let mut work = (0..width * n).map(&word).collect::<Vec<_>>();
            let mut expected = work.clone();
            plan.forward_batch(&mut expected, width).unwrap();
            boolean.forward_batch(&mut work, width);
            assert_eq!(work, expected);
        }
    }

    #[test]
    fn affine_substitution_and_zeta_agree() {
        for m in 0..=10 {
            let x64 = |i: usize| {
                Binary64::from_bits((i as u64).wrapping_mul(0x99a0_091a_ea0d_0cd1)).unwrap()
            };
            for shift in [Binary64::ZERO, x64(7)] {
                let plan = AdditiveNtt::<Binary64>::cantor(m, shift).unwrap();
                check_boolean(&plan, &Boolean::<Binary64>::new(m, shift), x64);
                let dirs = (0..m)
                    .map(|i| Binary64::from_bits(3 << i).unwrap())
                    .collect::<Vec<_>>();
                let plan = AdditiveNtt::new(&dirs, shift).unwrap();
                check_boolean(&plan, &Boolean::from_basis(&dirs, shift), x64);
            }
            let x128 = |i: usize| {
                Binary128::from_bits((i as u128).wrapping_mul(0x2b74c525ac27da7a_91833e2549c8c0bd))
                    .unwrap()
            };
            let plan = AdditiveNtt::<Binary128>::cantor(m, x128(29)).unwrap();
            check_boolean(&plan, &Boolean::<Binary128>::new(m, x128(29)), x128);
        }
    }

    fn check_prefix<F: BinaryField>(domain: &AdditiveNtt<F>, input: &[F]) {
        let n = domain.size();
        let mut expected = input.to_vec();
        domain.forward(&mut expected).unwrap();
        for count in 1..=n {
            let plan = Prefix::new(domain, count);
            let other = Contract::new(domain, count);
            let mut v = input.to_vec();
            other.discard_suffix(&mut v);
            assert_eq!(v[..count], expected[..count]);
            v.copy_from_slice(input);
            other.apply::<false>(&mut v);
            assert_eq!(v[..count], expected[..count]);
            assert_eq!(v[count..], input[count..]);
            other.apply::<true>(&mut v);
            assert_eq!(v, input);
            let mut work = input.to_vec();
            plan.discard_suffix(&mut work);
            assert_eq!(work[..count], expected[..count]);
            work.copy_from_slice(input);
            plan.apply::<false>(&mut work);
            assert_eq!(work[..count], expected[..count]);
            assert_eq!(work[count..], input[count..]);
            plan.apply::<true>(&mut work);
            assert_eq!(work, input);
            work[count..].fill(F::ZERO);
            domain.forward(&mut work).unwrap();
            let mut trimmed = input[..count].to_vec();
            plan.apply::<false>(&mut trimmed);
            assert_eq!(trimmed, work[..count]);
            plan.apply::<true>(&mut trimmed);
            assert_eq!(trimmed, input[..count]);
        }
    }

    #[test]
    fn every_cut_including_the_irregular_boundary() {
        for m in 0..=8 {
            let word = |i: usize| {
                Binary64::from_bits((i as u64).wrapping_mul(0x71ac_253e_d274_38af)).unwrap()
            };
            let input = (0..1 << m).map(|i| word(i + 5)).collect::<Vec<_>>();
            let domain = AdditiveNtt::<Binary64>::cantor(m, Binary64::ZERO).unwrap();
            check_prefix(&domain, &input);
            let dirs = (0..m)
                .map(|i| Binary64::from_bits(3 << i).unwrap())
                .collect::<Vec<_>>();
            let domain = AdditiveNtt::new(&dirs, word(13)).unwrap();
            check_prefix(&domain, &input);
        }
        let input = (1..=256)
            .map(|i| {
                Binary128::from_bits(
                    (i as u128).wrapping_mul(0xb7562b54_4ad040d2_abb58b4f_c92cc819),
                )
                .unwrap()
            })
            .collect::<Vec<_>>();
        let domain = AdditiveNtt::<Binary128>::cantor(8, input[0]).unwrap();
        check_prefix(&domain, &input);
    }

    fn check_taylor<F: BinaryField>(domain: &AdditiveNtt<F>, input: &[F]) {
        let t = Taylor::new(domain, false);
        let compact = Taylor::new(domain, true);
        let mut work = input.to_vec();
        t.convert::<false, 1>(&mut work);
        let mut reference = input.to_vec();
        domain.monomial_to_novel(&mut reference).unwrap();
        assert_eq!(work, reference);
        let mut other = input.to_vec();
        t.convert::<false, 2>(&mut other);
        assert_eq!(other, reference);
        t.convert::<true, 2>(&mut other);
        assert_eq!(other, input);
        compact.convert::<false, 2>(&mut other);
        assert_eq!(other, reference);
        compact.convert::<true, 2>(&mut other);
        assert_eq!(other, input);
        t.convert::<false, 3>(&mut other);
        assert_eq!(other, reference);
        t.convert::<true, 3>(&mut other);
        assert_eq!(other, input);
        let mut evaluations = work.clone();
        domain.forward(&mut evaluations).unwrap();
        for (i, &y) in evaluations.iter().enumerate() {
            let x = domain.point(i).unwrap();
            assert_eq!(y, input.iter().rev().fold(F::ZERO, |a, &c| a * x + c));
        }
        t.convert::<true, 1>(&mut work);
        assert_eq!(work, input);
        domain.novel_to_monomial(&mut reference).unwrap();
        assert_eq!(work, reference);
    }

    #[test]
    fn taylor_conversion_and_horner_agree() {
        for m in 0..=9 {
            let word = |i: usize| {
                Binary64::from_bits((i as u64).wrapping_mul(0x71ac_253e_d274_38af)).unwrap()
            };
            let input = (0..1 << m).map(|i| word(i + 5)).collect::<Vec<_>>();
            let domain = AdditiveNtt::<Binary64>::cantor(m, word(3)).unwrap();
            check_taylor(&domain, &input);
            let dirs = (0..m)
                .map(|i| Binary64::from_bits(3 << i).unwrap() * word(1))
                .collect::<Vec<_>>();
            let domain = AdditiveNtt::new(&dirs, word(13)).unwrap();
            check_taylor(&domain, &input);
        }
        let input = (1..=256)
            .map(|i| {
                Binary128::from_bits(
                    (i as u128).wrapping_mul(0xb7562b54_4ad040d2_abb58b4f_c92cc819),
                )
                .unwrap()
            })
            .collect::<Vec<_>>();
        let dirs = (0..8)
            .map(|i| Binary128::from_bits(5 << i).unwrap() * input[0])
            .collect::<Vec<_>>();
        let domain = AdditiveNtt::new(&dirs, input[1]).unwrap();
        check_taylor(&domain, &input);
    }
}
