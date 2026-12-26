//! Full-output agreement and alternating pairs of complete forward calls.

use super::kernel::{Plan64, Plan128, Strategy};
use kyet_field::{Binary64, Binary128, Field, Tower64, Tower128};
use kyet_polynomial::AdditiveNtt;
use std::{hint::black_box, time::Instant};

#[derive(Debug, Clone, Copy)]
enum Shift {
    Zero,
    Byte,
    Word,
    Full,
}

struct Case {
    log: usize,
    width: usize,
    shift: Shift,
    rounds: usize,
    reverse: bool,
    tower: bool,
    method: Strategy,
}

impl Case {
    fn compare<F: Field>(
        &self,
        source: &[F],
        mut base: impl FnMut(&mut [F]),
        mut test: impl FnMut(&mut [F]),
    ) {
        let mut a = source.to_vec();
        let mut b = a.clone();
        let repeats = (8192 / source.len()).max(1);
        let time = |v: &mut [F], f: &mut dyn FnMut(&mut [F])| {
            v.copy_from_slice(source);
            let start = Instant::now();
            for _ in 0..repeats {
                f(black_box(v));
            }
            black_box(v);
            start.elapsed().as_nanos()
        };
        base(&mut a);
        test(&mut b);
        assert!(
            a == b,
            "mismatch at log {} width {} shift {:?} {:?} tower {} index {:?}",
            self.log,
            self.width,
            self.shift,
            self.method,
            self.tower,
            a.iter().zip(&b).position(|(a, b)| a != b)
        );
        for sample in 0..self.rounds {
            let first = self.reverse ^ (sample % 2 == 1);
            let (before, after);
            if first {
                after = time(&mut b, &mut test);
                before = time(&mut a, &mut base);
            } else {
                before = time(&mut a, &mut base);
                after = time(&mut b, &mut test);
            }
            assert!(a == b);
            println!(
                "{}\t{}\t{}\t{}\t{:?}\t{:?}\t{}\t{}\t{}\t{}\t{}",
                size_of::<F>() * 8,
                self.log,
                self.width,
                if self.tower { "tower" } else { "binary" },
                self.shift,
                self.method,
                sample,
                first as u8,
                repeats,
                before,
                after
            );
        }
    }

    fn measure(&self, bits: usize) {
        macro_rules! field {
            ($b:ty,$t:ty,$p:ty) => {{
                let shift = match self.shift {
                    Shift::Zero => <$b>::ZERO,
                    Shift::Byte => <$t>::from_bits(0xa7).unwrap().to_binary(),
                    Shift::Word => <$t>::from_bits(0xb6a7).unwrap().to_binary(),
                    Shift::Full => {
                        <$b>::from_bits(0x7a23_f09a_3391_ef53_ef28_23e2_24c5_b348u128 as _).unwrap()
                    }
                };
                let plan = AdditiveNtt::<$b>::cantor(self.log, shift).unwrap();
                let mut candidate = if matches!(self.method, Strategy::Fast) {
                    <$p>::new(self.log, shift)
                } else {
                    <$p>::with_strategy(self.log, shift, self.method)
                };
                candidate.reserve(self.width);
                let mut state = 0x9fe0_ab65_ef45_fbf3u64;
                let mut next = || {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    u128::from(state)
                };
                let n = plan.size() * self.width;
                let input = (0..n)
                    .map(|i| {
                        let bits = match i {
                            0 => 0,
                            1 => u128::MAX,
                            2..=129 if n >= 256 => 1u128 << (i - 2),
                            _ => next() | (next() << 64),
                        };
                        <$b>::from_bits(bits as _).unwrap()
                    })
                    .collect::<Vec<_>>();
                let w = self.width;
                if self.tower {
                    let mut source = vec![<$t>::ZERO; n];
                    <$b>::to_tower_slice(&input, &mut source).unwrap();
                    let mut scratch = vec![<$b>::ZERO; n];
                    self.compare(
                        &source,
                        |x| {
                            if w == 1 {
                                plan.forward_tower(x, &mut scratch).unwrap()
                            } else {
                                <$t>::to_binary_slice(x, &mut scratch).unwrap();
                                plan.forward_batch(&mut scratch, w).unwrap();
                                <$b>::to_tower_slice(&scratch, x).unwrap();
                            }
                        },
                        |x| {
                            if w == 1 {
                                candidate.forward_tower(x)
                            } else {
                                candidate.forward_tower_batch(x, w)
                            }
                        },
                    );
                } else {
                    self.compare(
                        &input,
                        |x| {
                            if w == 1 {
                                plan.forward(x).unwrap()
                            } else {
                                plan.forward_batch(x, w).unwrap()
                            }
                        },
                        |x| {
                            if w == 1 {
                                candidate.forward(x)
                            } else {
                                candidate.forward_batch(x, w)
                            }
                        },
                    );
                }
            }};
        }
        match bits {
            64 => field!(Binary64, Tower64, Plan64),
            128 => field!(Binary128, Tower128, Plan128),
            _ => panic!("only 64 or 128 bits"),
        }
    }
}

fn choice<T: Copy>(v: &[T], reverse: bool) -> Vec<T> {
    let mut list = v.to_vec();
    if reverse {
        list.reverse();
    }
    list
}

/// Runs selected sizes and candidate strategies.
pub(super) fn run() {
    let mut args = std::env::args().skip(1);
    let rounds = args.next().map_or(0, |s| s.parse().unwrap());
    let reverse = args.next().is_some_and(|s| s == "1");
    let mut sizes = args
        .map(|s| s.parse::<usize>().unwrap())
        .collect::<Vec<_>>();
    if sizes.is_empty() {
        sizes.extend([8, 12, 16, 17]);
    }
    let widths = std::env::var("WIDTH").unwrap_or_else(|_| "1".into());
    let methods = std::env::var("METHODS").unwrap_or_default();
    let shifts = std::env::var("SHIFTS").unwrap_or_else(|_| "Zero".into());
    let modes = std::env::var("MODES").unwrap_or_else(|_| "binary,tower".into());
    let degrees = std::env::var("BITS").unwrap_or_else(|_| "64,128".into());
    let mut count = 0;
    println!(
        "bits\tlog_n\twidth\tcoordinates\tshift\tmethod\tsample\tfirst\trepeats\tbaseline_ns\tcandidate_ns"
    );
    use Strategy::*;
    for log in choice(&sizes, reverse) {
        for bits in choice(&[64, 128], reverse) {
            if !degrees.contains(&bits.to_string()) {
                continue;
            }
            for shift in choice(
                &[Shift::Zero, Shift::Byte, Shift::Word, Shift::Full],
                reverse,
            ) {
                if !shifts.contains(&format!("{shift:?}")) {
                    continue;
                }
                for width in widths.split(',').map(|s| s.parse::<usize>().unwrap()) {
                    for tower in choice(&[false, true], reverse) {
                        if !modes.contains(if tower { "tower" } else { "binary" }) {
                            continue;
                        }
                        for method in choice(
                            &[
                                Native, Byte, Packed, Split, Extended, Tile, Fused, Dual, Static,
                                Short, Paired, Masked, Fast,
                            ],
                            reverse,
                        ) {
                            if !methods.is_empty()
                                && !methods.split(',').any(|s| s == format!("{method:?}"))
                            {
                                continue;
                            }
                            Case {
                                log,
                                width,
                                shift,
                                rounds,
                                reverse,
                                tower,
                                method,
                            }
                            .measure(bits);
                            count += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(count > 0);
    eprintln!("Checked {count} cases with {rounds} measured pairs each.");
}

#[test]
fn agreement() {
    for bits in [64, 128] {
        for log in [0, 1, 7, 9, 12] {
            for width in [1, 3, 8] {
                for shift in [Shift::Zero, Shift::Byte, Shift::Word, Shift::Full] {
                    for method in [
                        Strategy::Packed,
                        Strategy::Split,
                        Strategy::Extended,
                        Strategy::Fused,
                        Strategy::Dual,
                        Strategy::Static,
                        Strategy::Short,
                        Strategy::Paired,
                        Strategy::Masked,
                        Strategy::Fast,
                    ] {
                        for tower in [false, true] {
                            Case {
                                log,
                                width,
                                shift,
                                rounds: 0,
                                reverse: false,
                                tower,
                                method,
                            }
                            .measure(bits);
                        }
                    }
                }
            }
        }
    }
}
