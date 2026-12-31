//! Independent Binary64 field kernel experiment. All data are native polynomial words.

use core::arch::aarch64::*;
use kyet_field::{Binary64 as F, Field};
use std::hint::black_box;
use std::time::Instant;

#[path = "issue.rs"]
mod issue;
#[path = "pairs.rs"]
mod pairs;
#[path = "wide.rs"]
mod wide;

type V = uint64x2_t;
const C: u64 = 0x1b;
const SERIAL: usize = 0;
const PACKED: usize = 1;
const TABLE: usize = 2;
const SHOUP: usize = 3;
const SHIFTS: usize = 4;
const MONT: usize = 5;
const MONT_TABLE: usize = 6;
const MONT_SHIFTS: usize = 7;

fn f(x: u64) -> F {
    F::from_bits(x).unwrap()
}

// Precompute X^64 * t = (X^64 + C) * q + r by polynomial division.
fn prepare(t: u64) -> (u64, u64) {
    // SAFETY: AES and NEON are enabled by the module gate.
    let carry = unsafe { vmull_p64(t, C) } >> 64;
    (t ^ carry as u64, (f(t) * f(C)).to_bits())
}

struct Row {
    t: Vec<u64>,
    q: Vec<u64>,
    r: Vec<u64>,
}

fn rows(log: usize, shift: u64) -> Vec<Row> {
    let mut basis: Vec<_> = (0..log).map(|i| f(1 << i)).collect();
    let mut offset = f(shift);
    (0..log)
        .map(|i| {
            let c = basis[i];
            let normalizer = c.try_inverse().unwrap();
            let mut t = Vec::with_capacity(1 << (log - i - 1));
            t.push((offset * normalizer).to_bits());
            for v in &mut basis[i + 1..] {
                let weight = (*v * normalizer).to_bits();
                for j in 0..t.len() {
                    t.push(t[j] ^ weight);
                }
                *v *= *v + c;
            }
            offset *= offset + c;
            let (q, r) = t.iter().copied().map(prepare).unzip();
            Row { t, q, r }
        })
        .collect()
}

// The scalar comparison uses the same optimized Binary64 PMULL path as the library.
fn scalar(data: &mut [u64], rows: &[Row]) {
    for (i, row) in rows.iter().enumerate().rev() {
        let h = 1 << i;
        for (pair, &t) in data.chunks_exact_mut(2 * h).zip(&row.t) {
            let (left, right) = pair.split_at_mut(h);
            for (a, b) in left.iter_mut().zip(right) {
                *a ^= (f(*b) * f(t)).to_bits();
                *b ^= *a;
            }
        }
    }
}

#[inline(always)]
fn xor3(a: V, b: V, c: V) -> V {
    // SAFETY: the module requires NEON. EOR3 also requires SHA3.
    unsafe {
        #[cfg(target_feature = "sha3")]
        {
            veor3q_u64(a, b, c)
        }
        #[cfg(not(target_feature = "sha3"))]
        {
            veorq_u64(veorq_u64(a, b), c)
        }
    }
}

#[inline(always)]
fn low(a: V, b: V) -> V {
    // SAFETY: AES and NEON are enabled by the module gate.
    unsafe { vreinterpretq_u64_p128(vmull_p64(vgetq_lane_u64::<0>(a), vgetq_lane_u64::<0>(b))) }
}

#[inline(always)]
fn high(a: V, b: V) -> V {
    // SAFETY: AES and NEON are enabled by the module gate.
    unsafe {
        vreinterpretq_u64_p128(vmull_high_p64(
            vreinterpretq_p64_u64(a),
            vreinterpretq_p64_u64(b),
        ))
    }
}

// For the serial fold tabulate C*k, and for Montgomery tabulate high(C*(k<<60)).
const fn correction(montgomery: bool) -> [u8; 16] {
    let mut bytes = [0; 16];
    let mut k = 0;
    while k < 16 {
        let p = k ^ (k << 1) ^ (k << 3) ^ (k << 4);
        bytes[k] = if montgomery { (p >> 4) as u8 } else { p as u8 };
        k += 1;
    }
    bytes
}

#[inline(always)]
fn lookup<const MONTGOMERY: bool>(k: V) -> V {
    // SAFETY: this is a register shuffle. Each table contains exactly 16 bytes.
    unsafe {
        let table = if MONTGOMERY {
            correction(true)
        } else {
            correction(false)
        };
        vreinterpretq_u64_u8(vqtbl1q_u8(
            vld1q_u8(table.as_ptr()),
            vreinterpretq_u8_u64(k),
        ))
    }
}

#[inline(always)]
fn add_product<const K: usize>(a: V, b: V, t: V, q: V, r: V) -> V {
    // SAFETY: compile-time target features cover these register-only instructions.
    unsafe {
        let c = vdupq_n_u64(C);
        if K <= TABLE {
            let (p0, p1) = (low(b, t), high(b, t));
            let (m0, m1) = (high(p0, c), high(p1, c));
            if K == SERIAL {
                let x = xor3(p0, m0, high(m0, c));
                let y = xor3(p1, m1, high(m1, c));
                return veorq_u64(a, vzip1q_u64(x, y));
            }
            let p = vzip1q_u64(p0, p1);
            let m = vzip1q_u64(m0, m1);
            let next = if K == TABLE {
                lookup::<false>(vzip2q_u64(m0, m1))
            } else {
                vzip1q_u64(high(m0, c), high(m1, c))
            };
            return veorq_u64(xor3(a, p, m), next);
        }
        if K <= SHIFTS {
            let p = vzip1q_u64(low(b, t), high(b, t));
            let (q0, q1) = (low(b, q), high(b, q));
            if K == SHOUP {
                return xor3(a, p, vzip1q_u64(high(q0, c), high(q1, c)));
            }
            let u = vzip2q_u64(q0, q1);
            let v = veorq_u64(u, vshlq_n_u64::<3>(u));
            return xor3(veorq_u64(a, p), v, vshlq_n_u64::<1>(v));
        }
        let p = vzip2q_u64(low(b, r), high(b, r));
        let z = vzip1q_u64(low(b, q), high(b, q));
        let carry = if K == MONT_TABLE {
            lookup::<true>(vshrq_n_u64::<60>(z))
        } else if K == MONT_SHIFTS {
            xor3(
                vshrq_n_u64::<63>(z),
                vshrq_n_u64::<61>(z),
                vshrq_n_u64::<60>(z),
            )
        } else {
            vzip2q_u64(low(z, c), high(z, c))
        };
        veorq_u64(xor3(a, p, z), carry)
    }
}

#[inline(always)]
fn group<const K: usize, const LANES: usize>(a: &mut [u64], b: &mut [u64], row: &Row, j: usize) {
    // SAFETY: both slices have the same power-of-two length divisible by 2*LANES.
    // The safe indexing below also checks the row bounds before any stores.
    unsafe {
        let t = vdupq_n_u64(if K < MONT { row.t[j] } else { 0 });
        let q = vdupq_n_u64(if K >= SHOUP { row.q[j] } else { 0 });
        let r = vdupq_n_u64(if K >= MONT { row.r[j] } else { 0 });
        for (aa, bb) in a
            .chunks_exact_mut(2 * LANES)
            .zip(b.chunks_exact_mut(2 * LANES))
        {
            for k in 0..LANES {
                let src = aa.as_mut_ptr().add(2 * k);
                let dst = bb.as_mut_ptr().add(2 * k);
                let hi = vld1q_u64(dst);
                let lo = add_product::<K>(vld1q_u64(src), hi, t, q, r);
                vst1q_u64(src, lo);
                vst1q_u64(dst, veorq_u64(lo, hi));
            }
        }
    }
}

#[inline(never)]
fn transform<const K: usize, const LANES: usize>(data: &mut [u64], rows: &[Row]) {
    for (i, row) in rows.iter().enumerate().skip(1).rev() {
        let h = 1 << i;
        for (j, pair) in data.chunks_exact_mut(2 * h).enumerate() {
            let (a, b) = pair.split_at_mut(h);
            if h >= 2 * LANES {
                group::<K, LANES>(a, b, row, j)
            } else {
                group::<K, 1>(a, b, row, j)
            }
        }
    }
    let row = &rows[0];
    for (j, four) in data.chunks_exact_mut(4).enumerate() {
        // SAFETY: LD2 reads exactly four words. Each twiddle load checks two words.
        unsafe {
            let read = |v: &[u64]| vld1q_u64(v[2 * j..2 * j + 2].as_ptr());
            let pair = vld2q_u64(four.as_ptr());
            let zero = vdupq_n_u64(0);
            let t = if K < MONT { read(&row.t) } else { zero };
            let q = if K >= SHOUP { read(&row.q) } else { zero };
            let r = if K >= MONT { read(&row.r) } else { zero };
            let a = add_product::<K>(pair.0, pair.1, t, q, r);
            vst2q_u64(four.as_mut_ptr(), uint64x2x2_t(a, veorq_u64(a, pair.1)));
        }
    }
}

type Kernel<T, R> = fn(&mut [T], &[R]);
type Transform = Kernel<u64, Row>;

fn kernels() -> Vec<(String, Transform)> {
    let mut ks = vec![("scalar".to_owned(), scalar as Transform)];
    macro_rules! family {
        ($name:literal,$k:ident) => {
            for (n, f) in [
                (2, transform::<$k, 1> as Transform),
                (4, transform::<$k, 2>),
                (8, transform::<$k, 4>),
                (16, transform::<$k, 8>),
                (32, transform::<$k, 16>),
            ] {
                ks.push((format!("{}-{n}", $name), f));
            }
        };
    }
    family!("serial", SERIAL);
    family!("packed", PACKED);
    family!("table", TABLE);
    family!("shoup", SHOUP);
    family!("shifts", SHIFTS);
    family!("mont", MONT);
    family!("mont-table", MONT_TABLE);
    family!("mont-shifts", MONT_SHIFTS);
    pairs::append(&mut ks);
    if let Ok(names) = std::env::var("FILTER") {
        ks.retain(|(n, _)| n == "scalar" || names.split(',').any(|prefix| n.starts_with(prefix)));
    }
    ks
}

fn next(x: &mut u64) -> u64 {
    *x ^= *x << 13;
    *x ^= *x >> 7;
    *x ^= *x << 17;
    *x
}

fn verify(ks: &[(String, Transform)]) {
    check_products();
    let mut s = 0x75b1_e526_ba50_24c7;
    for log in 2..=10 {
        for shift in [0, u64::MAX, next(&mut s)] {
            let plan = rows(log, shift);
            let source: Vec<_> = (0..1 << log).map(|_| next(&mut s)).collect();
            let mut reference = source.clone();
            scalar(&mut reference, &plan);
            if log <= 5 {
                assert_eq!(reference, direct(&source, shift));
            }
            for (name, k) in ks {
                let mut actual = source.clone();
                k(&mut actual, &plan);
                assert_eq!(actual, reference, "{name} size 2^{log} shift {shift:x}");
            }
        }
    }
}

/// Runs the requested timing experiment or a differential correctness check.
pub(super) fn run() {
    let rounds: usize = std::env::var("ROUNDS").map_or(9, |s| s.parse().unwrap());
    if std::env::var_os("PROBE").is_some() {
        return issue::run(rounds);
    }
    assert!(rounds > 0);
    let work: usize = std::env::var("WORK").map_or(1 << 21, |s| s.parse().unwrap());
    assert!(work > 0);
    let logs: Vec<_> = std::env::args()
        .skip(1)
        .map(|s| s.parse::<usize>().unwrap())
        .collect();
    assert!(logs.iter().all(|n| (2..=22).contains(n)));
    if !logs.is_empty() {
        print!("log_n\tkernel\titerations\tmedian_ns\tcontrol_ratio");
        for i in 1..=rounds {
            print!("\tns_{i}");
        }
        println!();
    }
    if std::env::var_os("WIDE").is_some() {
        return wide::run(&logs, rounds, work);
    }
    let ks = kernels();
    verify(&ks);
    if logs.is_empty() {
        eprintln!(
            "Checked {} kernels. Pass one or more log lengths (2..=22) for timings.",
            ks.len()
        );
        return;
    }
    let mut s = 0x92b5_b9f0_326c_20eb;
    for log in logs {
        let n = 1 << log;
        let plan = rows(log, 0xc243_a68a_971f_e80e);
        let source: Vec<_> = (0..n).map(|_| next(&mut s)).collect();
        compare(&ks, &source, &plan, rounds, work, &mut s);
    }
}

fn compare<T: Copy + Eq + core::fmt::Debug, R>(
    ks: &[(String, Kernel<T, R>)],
    source: &[T],
    plan: &[R],
    rounds: usize,
    work: usize,
    s: &mut u64,
) {
    let n = source.len();
    let log = plan.len();
    let mut expected = source.to_vec();
    ks[0].1(&mut expected, plan);
    let mut data = source.to_vec();
    let iterations = work.div_ceil(n * log);
    let mut order: Vec<_> = (0..ks.len()).collect();
    let mut shuffle = next(s) ^ std::env::var("NTT_SEED").map_or(0, |s| s.parse::<u64>().unwrap());
    let mut samples = vec![Vec::with_capacity(rounds); ks.len()];
    for round in 0..=rounds {
        for i in (1..order.len()).rev() {
            let j = next(&mut shuffle) as usize % (i + 1);
            order.swap(i, j);
        }
        for &i in &order {
            let (name, k) = &ks[i];
            data.copy_from_slice(source);
            if round == 0 {
                k(&mut data, plan);
                assert_eq!(data, expected, "{name} size 2^{log}");
                continue;
            }
            let start = Instant::now();
            for _ in 0..iterations {
                k(black_box(&mut data), black_box(plan));
                black_box(&data);
            }
            let ns = start.elapsed().as_nanos() as f64 / iterations as f64;
            samples[i].push(ns);
        }
    }
    if rounds == 0 {
        return;
    }
    let median = |v: &[f64]| {
        let mut sorted = v.to_vec();
        sorted.sort_unstable_by(f64::total_cmp);
        (sorted[rounds / 2] + sorted[(rounds - 1) / 2]) * 0.5
    };
    let control = median(&samples[0]);
    for ((name, _), v) in ks.iter().zip(samples) {
        let m = median(&v);
        print!("{log}\t{name}\t{iterations}\t{m:.2}\t{:.5}", control / m);
        for ns in v {
            print!("\t{ns:.2}");
        }
        println!();
    }
}

// A small independent evaluation uses the defining products, not the plan recurrence.
fn direct(source: &[u64], shift: u64) -> Vec<u64> {
    (0..source.len())
        .map(|j| {
            let point = f(shift ^ j as u64);
            let mut basis = vec![F::ONE];
            while basis.len() < source.len() {
                let n = basis.len();
                let subspace = |x: F| (0..n).fold(F::ONE, |p, k| p * (x + f(k as u64)));
                let w = subspace(point) / subspace(f(n as u64));
                for i in 0..n {
                    basis.push(basis[i] * w);
                }
            }
            basis
                .into_iter()
                .zip(source)
                .fold(F::ZERO, |s, (b, &a)| s + b * f(a))
                .to_bits()
        })
        .collect()
}

fn check_products() {
    use pairs::{from_words, words};
    let inputs = || (0..64).map(|i| 1u64 << i).chain([0, u64::MAX]);
    let zero = from_words([0, 0]);
    for x in inputs() {
        for y in inputs() {
            let (q0, r0) = prepare(y);
            let (q1, r1) = prepare(!y);
            let (a, t) = (from_words([x, !x]), from_words([y, !y]));
            let (q, r) = (from_words([q0, q1]), from_words([r0, r1]));
            let expected = [(f(x) * f(y)).to_bits(), (f(!x) * f(!y)).to_bits()];
            for product in [
                add_product::<SERIAL>(zero, a, t, q, r),
                add_product::<PACKED>(zero, a, t, q, r),
                add_product::<TABLE>(zero, a, t, q, r),
                add_product::<SHOUP>(zero, a, t, q, r),
                add_product::<SHIFTS>(zero, a, t, q, r),
                add_product::<MONT>(zero, a, t, q, r),
                add_product::<MONT_TABLE>(zero, a, t, q, r),
                add_product::<MONT_SHIFTS>(zero, a, t, q, r),
            ] {
                assert_eq!(words(product), expected, "{x:x} * {y:x}");
            }
        }
    }
}

#[test]
fn binary64() {
    verify(&kernels());
}

#[test]
fn wide_fields() {
    wide::run(&[], 0, 1);
}
