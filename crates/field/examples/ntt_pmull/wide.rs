//! Binary128 and Quadratic128 kernels, each checked against its own native field.
//! The mixed transform has Quadratic128 data and Binary64 twiddles.

use super::*;
use kyet_field::{Binary128 as B, ExtensionField, Quadratic128 as Q};
use pairs::{from_words, words};

type Word = [u64; 2];
struct WideRow {
    raw: Vec<Word>,
    prepared: Vec<[Word; 2]>,
}

const B_NATIVE: usize = 0;
const B_SCHOOL: usize = 1;
const B_LINEAR: usize = 2;
const B_RUNTIME: usize = 3;
const Q_NATIVE: usize = 4;
const Q_LAZY: usize = 5;
const Q_TABLE: usize = 6;
const Q_LINEAR: usize = 7;
const MIX_NATIVE: usize = 8;
const MIX_VIA: usize = 9;
const MIX_PAIR: usize = 10;
const MIX_TABLE: usize = 11;

fn binary([a, b]: Word) -> B {
    B::from_bits(u128::from(a) | (u128::from(b) << 64)).unwrap()
}

fn split(x: B) -> Word {
    [x.to_bits() as u64, (x.to_bits() >> 64) as u64]
}

fn quadratic([a, b]: Word) -> Q {
    Q::new(f(a), f(b))
}

fn unpack(q: Q) -> Word {
    let (a, b) = q.into_components();
    [a.to_bits(), b.to_bits()]
}

fn prepare(t: Word, is_binary: bool) -> [Word; 2] {
    if is_binary {
        let r = split(binary(t) * binary([0, 1]));
        [[t[0], r[0]], [t[1], r[1]]]
    } else {
        [t, [t[1], (f(t[0]) + f(t[1]) * f(2)).to_bits()]]
    }
}

fn plan<T: Field>(
    log: usize,
    offset: Word,
    pack: fn(Word) -> T,
    unpack: fn(T) -> Word,
    is_binary: bool,
) -> Vec<WideRow> {
    let mut basis: Vec<_> = (0..log).map(|i| pack([1 << i, 0])).collect();
    let mut shift = pack(offset);
    (0..log)
        .map(|i| {
            let c = basis[i];
            let normal = c.try_inverse().unwrap();
            let mut row = vec![shift * normal];
            for x in &mut basis[i + 1..] {
                let b = *x * normal;
                for j in 0..row.len() {
                    row.push(row[j] + b);
                }
                *x *= *x + c;
            }
            shift *= shift + c;
            let raw: Vec<_> = row.into_iter().map(unpack).collect();
            let prepared = raw.iter().map(|&t| prepare(t, is_binary)).collect();
            WideRow { raw, prepared }
        })
        .collect()
}

// Multiplication by X^64 modulo X^128 + 0x87 by swapping limbs and
// correcting the new low limb by (0x87 ^ 1) times the old high limb.
#[inline(always)]
fn fold(p: V) -> V {
    // SAFETY: NEON and AES are enabled throughout this module.
    unsafe { veorq_u64(vextq_u64::<1>(p, p), high(p, vdupq_n_u64(0x86))) }
}

#[inline(always)]
fn reduce_pair<const TABLE: bool>(x: V, y: V) -> V {
    // SAFETY: NEON and AES are enabled throughout this module.
    unsafe {
        let c = vdupq_n_u64(C);
        let (p, q) = (high(x, c), high(y, c));
        let z = if TABLE {
            lookup::<false>(vzip2q_u64(p, q))
        } else {
            vzip1q_u64(high(p, c), high(q, c))
        };
        xor3(vzip1q_u64(x, y), vzip1q_u64(p, q), z)
    }
}

#[inline(always)]
fn multiply<const K: usize>(x: Word, [t, u]: [Word; 2]) -> Word {
    if K == B_NATIVE {
        return split(binary(x) * binary(t));
    }
    if K == Q_NATIVE || K == MIX_VIA {
        return unpack(quadratic(x) * quadratic(t));
    }
    if K == MIX_NATIVE {
        return unpack(quadratic(x).mul_base(f(t[0])));
    }
    // SAFETY: NEON and AES are enabled throughout this module.
    unsafe {
        let (a, b, d) = (from_words(x), from_words(t), from_words(u));
        if K == B_SCHOOL {
            let flip = vextq_u64::<1>(b, b);
            let m = xor3(low(a, flip), high(a, flip), fold(high(a, b)));
            return words(veorq_u64(low(a, b), fold(m)));
        }
        if K == B_LINEAR || K == B_RUNTIME {
            let (s, v) = if K == B_RUNTIME {
                let r = fold(b);
                (vzip1q_u64(b, r), vzip2q_u64(b, r))
            } else {
                (b, d)
            };
            let mid = veorq_u64(low(a, v), high(a, v));
            return words(xor3(low(a, s), high(a, s), fold(mid)));
        }
        if K == Q_LINEAR {
            let p = veorq_u64(low(a, b), high(a, b));
            let q = veorq_u64(low(a, d), high(a, d));
            return words(reduce_pair::<true>(p, q));
        }
        if K == Q_LAZY || K == Q_TABLE {
            let m = high(a, b);
            let p = veorq_u64(low(a, b), m);
            let add = |v| veorq_u64(v, vextq_u64::<1>(v, v));
            // An unreduced degree-126 product can be shifted by one in 128 bits.
            let shifted = vreinterpretq_u64_p128(vreinterpretq_p128_u64(m) << 1);
            let q = xor3(low(add(a), add(b)), p, shifted);
            return words(if K == Q_TABLE {
                reduce_pair::<true>(p, q)
            } else {
                reduce_pair::<false>(p, q)
            });
        }
        let c = vdupq_n_u64(t[0]);
        let (p, q) = (low(a, c), high(a, c));
        words(if K == MIX_TABLE {
            reduce_pair::<true>(p, q)
        } else {
            reduce_pair::<false>(p, q)
        })
    }
}

#[inline(never)]
fn transform<const K: usize>(data: &mut [Word], rows: &[WideRow]) {
    for (i, row) in rows.iter().enumerate().rev() {
        let h = 1 << i;
        for (j, pair) in data.chunks_exact_mut(2 * h).enumerate() {
            let t = if K == B_LINEAR || K == Q_LINEAR {
                row.prepared[j]
            } else {
                [row.raw[j], [0, 0]]
            };
            let (lo, hi) = pair.split_at_mut(h);
            for (a, b) in lo.iter_mut().zip(hi) {
                let y = multiply::<K>(*b, t);
                for k in 0..2 {
                    a[k] ^= y[k];
                    b[k] ^= a[k];
                }
            }
        }
    }
}

/// Checks the 128-bit field products and compares each complete transform.
pub(super) fn run(logs: &[usize], rounds: usize, work: usize) {
    check_products();
    type K = Kernel<Word, WideRow>;
    let cases: [[(&str, K); 4]; 3] = [
        [
            ("binary-native", transform::<B_NATIVE>),
            ("binary-school", transform::<B_SCHOOL>),
            ("binary-prepared", transform::<B_LINEAR>),
            ("binary-runtime", transform::<B_RUNTIME>),
        ],
        [
            ("quadratic-native", transform::<Q_NATIVE>),
            ("quadratic-lazy", transform::<Q_LAZY>),
            ("quadratic-table", transform::<Q_TABLE>),
            ("quadratic-prepared", transform::<Q_LINEAR>),
        ],
        [
            ("mixed-native", transform::<MIX_NATIVE>),
            ("mixed-full", transform::<MIX_VIA>),
            ("mixed-pair", transform::<MIX_PAIR>),
            ("mixed-table", transform::<MIX_TABLE>),
        ],
    ];
    let mut seed = 0x5f06_f289_56c1_34b7;
    for (field, ks) in cases.into_iter().enumerate() {
        let ks = ks.map(|(name, k)| (name.to_owned(), k));
        for (i, log) in (2..=10).chain(logs.iter().copied()).enumerate() {
            let n = 1 << log;
            let high = if field == 2 { 0 } else { next(&mut seed) };
            let shift = [next(&mut seed), high];
            let rows = if field == 0 {
                plan(log, shift, binary, split, true)
            } else {
                plan(log, shift, quadratic, unpack, false)
            };
            let source: Vec<_> = (0..n).map(|_| [next(&mut seed), next(&mut seed)]).collect();
            let samples = if i < 9 { 0 } else { rounds };
            compare(&ks, &source, &rows, samples, work, &mut seed);
        }
    }
}

fn check_products() {
    let inputs = || {
        (0..128)
            .map(|i| 1u128 << i)
            .chain([0, u128::MAX])
            .map(|b| [b as u64, (b >> 64) as u64])
    };
    for x in inputs() {
        for y in inputs() {
            let arg = [y, [0, 0]];
            let b = multiply::<B_NATIVE>(x, arg);
            assert_eq!(multiply::<B_SCHOOL>(x, arg), b);
            assert_eq!(multiply::<B_RUNTIME>(x, arg), b);
            assert_eq!(multiply::<B_LINEAR>(x, prepare(y, true)), b);
            let q = multiply::<Q_NATIVE>(x, arg);
            assert_eq!(multiply::<Q_LAZY>(x, arg), q);
            assert_eq!(multiply::<Q_TABLE>(x, arg), q);
            assert_eq!(multiply::<Q_LINEAR>(x, prepare(y, false)), q);
            if y[1] == 0 {
                assert_eq!(multiply::<MIX_NATIVE>(x, arg), q);
                assert_eq!(multiply::<MIX_PAIR>(x, arg), q);
                assert_eq!(multiply::<MIX_TABLE>(x, arg), q);
            }
        }
    }
}
