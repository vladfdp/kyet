//! Two additive factor tables shared across all levels of one Cantor domain.
//!
//! For j selecting a parent block, t(j) and l(j) are the same linear functions
//! of the bits of j at every pair of levels. The upper table supplies the
//! contribution fixed throughout a segment of the lower table. With no
//! compression the lower table contains all factors and the upper table is empty.

#[path = "ops.rs"]
pub(super) mod ops;
use core::arch::aarch64::*;
use core::marker::PhantomData;
use kyet_field::{Binary64 as F, Binary128 as G, Field};
use ops::{V, high, lanes, low, swap, xor, xor3, zip, zip_high};

type Wide = [V; 2];

// A cell is the native input for one register. A factor record is the
// representation of both t and l. Products can overlap at the middle limb.
trait Ops {
    type Field: Field;
    type Cell: Copy;
    type Record: Copy;
    type Col: Copy;
    const NARROW: bool;

    fn basis(i: usize) -> Self::Field;
    fn record(pair: [Self::Field; 2]) -> Self::Record;
    fn delta() -> Self::Col;
    fn cells(data: &mut [Self::Field]) -> &mut [Self::Cell];
    fn load(x: Self::Cell) -> V;
    fn save(x: V) -> Self::Cell;
    fn join<const SPLIT: bool>(lo: Self::Record, hi: Self::Record, d: Self::Col) -> [Self::Col; 3];
    fn adjacent<const SPLIT: bool>(
        _: [Self::Record; 2],
        _: Self::Record,
        _: Self::Col,
    ) -> [Self::Col; 3] {
        unreachable!()
    }
    fn mul(x: V, t: Self::Col) -> Wide;
    fn mac(p: Wide, x: V, t: Self::Col) -> Wide;
    fn reduce(z: Wide) -> V;
}

struct Narrow;
impl Ops for Narrow {
    type Field = F;
    type Cell = [F; 2];
    type Record = V;
    type Col = V;
    const NARROW: bool = true;

    fn basis(i: usize) -> F {
        F::CANTOR_BASIS[i]
    }
    fn record(pair: [F; 2]) -> V {
        Self::load(pair)
    }
    fn delta() -> V {
        let d = Self::basis(1).to_bits();
        lanes(d, d)
    }
    fn cells(data: &mut [F]) -> &mut [[F; 2]] {
        data.as_chunks_mut::<2>().0
    }
    #[inline(always)]
    fn load([a, b]: [F; 2]) -> V {
        lanes(a.to_bits(), b.to_bits())
    }
    #[inline(always)]
    fn save(x: V) -> [F; 2] {
        // SAFETY: NEON is enabled. Both lanes are initialized u64s.
        let words = unsafe { [vgetq_lane_u64::<0>(x), vgetq_lane_u64::<1>(x)] };
        words.map(|w| F::from_bits(w).unwrap())
    }

    #[inline(always)]
    fn join<const SPLIT: bool>(lo: V, hi: V, d: V) -> [V; 3] {
        let v = if SPLIT { xor(lo, hi) } else { lo };
        let l = zip_high(v, v);
        [zip(v, v), l, xor(l, d)]
    }

    #[inline(always)]
    fn adjacent<const SPLIT: bool>([a, b]: [V; 2], hi: V, d: V) -> [V; 3] {
        let [a, b] = if SPLIT {
            [xor(a, hi), xor(b, hi)]
        } else {
            [a, b]
        };
        let l = zip_high(a, b);
        [zip(a, b), l, xor(l, d)]
    }

    #[inline(always)]
    fn mul(x: V, t: V) -> Wide {
        [low(x, t), high(x, t)]
    }

    #[inline(always)]
    fn mac([p, q]: Wide, x: V, t: V) -> Wide {
        [xor(p, low(x, t)), xor(q, high(x, t))]
    }

    #[inline(always)]
    fn reduce([p, q]: Wide) -> V {
        ops::residues([p, q])
    }
}

#[inline(always)]
fn bits(x: G) -> V {
    // SAFETY: NEON is enabled. Binary128 uses all polynomial bits.
    unsafe { vreinterpretq_u64_p128(x.to_bits()) }
}

#[inline(always)]
fn shifted(t: V) -> V {
    // Multiply by X^64. Swapping the limbs includes the constant bit
    // of 0x87 for free, so the remaining carry multiplier is 0x86.
    xor(swap(t), high(t, lanes(0, 0x86)))
}

#[inline(always)]
fn columns(t: V) -> Wide {
    let v = shifted(t);
    [zip(t, v), zip_high(t, v)]
}

// The linearity of the shifted columns lets us choose whether each segment
// reconstructs them before or after their upper/lower contributions are added.
trait Layout {
    type Record: Copy;
    fn record(raw: Wide) -> Self::Record;
    fn join<const SPLIT: bool>(lo: Self::Record, hi: Self::Record) -> [Wide; 2];
}

struct Prepared;
impl Layout for Prepared {
    type Record = [Wide; 2];
    fn record(raw: Wide) -> Self::Record {
        raw.map(columns)
    }
    #[inline(always)]
    fn join<const SPLIT: bool>(lo: Self::Record, hi: Self::Record) -> [Wide; 2] {
        if SPLIT {
            core::array::from_fn(|i| core::array::from_fn(|j| xor(lo[i][j], hi[i][j])))
        } else {
            lo
        }
    }
}

struct Runtime;
impl Layout for Runtime {
    type Record = Wide;
    fn record(raw: Wide) -> Wide {
        raw
    }
    #[inline(always)]
    fn join<const SPLIT: bool>(lo: Wide, hi: Wide) -> [Wide; 2] {
        let factors = if SPLIT {
            [xor(lo[0], hi[0]), xor(lo[1], hi[1])]
        } else {
            lo
        };
        factors.map(columns)
    }
}

struct Full<L>(PhantomData<L>);
impl<L: Layout> Ops for Full<L> {
    type Field = G;
    type Cell = G;
    type Record = L::Record;
    type Col = Wide;
    const NARROW: bool = false;
    fn basis(i: usize) -> G {
        G::CANTOR_BASIS[i]
    }
    fn record(pair: [G; 2]) -> L::Record {
        L::record(pair.map(bits))
    }
    fn delta() -> Wide {
        columns(bits(Self::basis(1)))
    }
    fn cells(data: &mut [G]) -> &mut [G] {
        data
    }
    #[inline(always)]
    fn load(x: G) -> V {
        bits(x)
    }
    #[inline(always)]
    fn save(x: V) -> G {
        // SAFETY: NEON is enabled. Both limbs are valid field bits.
        G::from_bits(unsafe { vreinterpretq_p128_u64(x) }).unwrap()
    }
    #[inline(always)]
    fn join<const SPLIT: bool>(lo: L::Record, hi: L::Record, d: Wide) -> [Wide; 3] {
        let [t, l] = L::join::<SPLIT>(lo, hi);
        [t, l, [xor(l[0], d[0]), xor(l[1], d[1])]]
    }
    #[inline(always)]
    fn mul(x: V, t: Wide) -> Wide {
        t.map(|c| xor(low(x, c), high(x, c)))
    }
    #[inline(always)]
    fn mac(p: Wide, x: V, t: Wide) -> Wide {
        core::array::from_fn(|i| xor3(p[i], low(x, t[i]), high(x, t[i])))
    }
    #[inline(always)]
    fn reduce([p, q]: Wide) -> V {
        xor3(p, swap(q), high(q, lanes(0, 0x86)))
    }
}

// Eliminate one reduction by contributing the same product to both child rows.
#[inline(always)]
fn quad<S: Ops>([a, b, c, d]: [V; 4], [t, l, r]: [S::Col; 3]) -> [V; 4] {
    let p = S::mul(c, t);
    let b = xor(b, S::reduce(S::mul(d, t)));
    let d = xor(d, b);
    let x = xor(a, S::reduce(S::mac(p, b, l)));
    let z = xor3(a, c, S::reduce(S::mac(p, d, r)));
    [x, xor(x, b), z, xor(z, d)]
}

#[inline(always)]
fn leaf<S: Ops, const SPLIT: bool>(
    data: &mut [S::Cell],
    lo: &[S::Record],
    hi: S::Record,
    d: S::Col,
) {
    if S::NARROW {
        // Four cells contain two independent blocks. Align their
        // corresponding coefficients before using both halves of a register.
        for (x, &pair) in data
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(lo.as_chunks::<2>().0)
        {
            let [a, b, c, e] = x.map(S::load);
            let u = [zip(a, c), zip_high(a, c), zip(b, e), zip_high(b, e)];
            let [a, b, c, e] = quad::<S>(u, S::adjacent::<SPLIT>(pair, hi, d));
            *x = [zip(a, b), zip(c, e), zip_high(a, b), zip_high(c, e)].map(S::save);
        }
    } else {
        for (x, &v) in data.as_chunks_mut::<4>().0.iter_mut().zip(lo) {
            *x = quad::<S>(x.map(S::load), S::join::<SPLIT>(v, hi, d)).map(S::save);
        }
    }
}

#[inline(always)]
fn block<S: Ops>(quarters: [&mut [S::Cell]; 4], f: [S::Col; 3]) {
    let [a, b, c, d] = quarters.map(|q| q.as_chunks_mut::<2>().0);
    for (((a, b), c), d) in a.iter_mut().zip(b).zip(c).zip(d) {
        for i in 0..2 {
            let v = [a[i], b[i], c[i], d[i]].map(S::load);
            [a[i], b[i], c[i], d[i]] = quad::<S>(v, f).map(S::save);
        }
    }
}

#[inline(always)]
fn interior<S: Ops, const SPLIT: bool>(
    data: &mut [S::Cell],
    lo: &[S::Record],
    hi: S::Record,
    d: S::Col,
    first: bool,
    h: usize,
) {
    for (i, (x, &v)) in data.chunks_exact_mut(4 * h).zip(lo).enumerate() {
        let (l, r) = x.split_at_mut(2 * h);
        let (a, b) = l.split_at_mut(h);
        let (c, e) = r.split_at_mut(h);
        if i == 0 && first {
            // At j=0 the parent and left factors both vanish.
            for (((a, b), c), e) in a.iter().zip(b).zip(c).zip(e) {
                let t = xor(S::load(*b), S::load(*e));
                let z = xor3(S::load(*a), S::load(*c), S::reduce(S::mul(t, d)));
                *b = S::save(xor(S::load(*a), S::load(*b)));
                *c = S::save(z);
                *e = S::save(xor(t, z));
            }
        } else {
            let f = S::join::<SPLIT>(v, hi, d);
            // Here i >= 2. Even a narrow quarter contains two cells.
            block::<S>([a, b, c, e], f);
        }
    }
}

// Incrementing j flips exactly one prefix of its bits. The two lists of
// cumulative changes generate each table in linear time.
fn records<S: Ops>(start: usize, len: usize) -> Vec<S::Record> {
    let mut deltas = [[S::Field::ZERO; 2]; 20];
    let mut step = [S::Field::ZERO; 2];
    for (k, d) in deltas.iter_mut().take(len.ilog2() as usize).enumerate() {
        step[0] += S::basis(start + k + 1);
        step[1] += S::basis(start + k + 2);
        *d = step;
    }
    let mut factor = [S::Field::ZERO; 2];
    (0..len)
        .map(|j| {
            if j > 0 {
                let [t, l] = deltas[j.trailing_zeros() as usize];
                factor[0] += t;
                factor[1] += l;
            }
            S::record(factor)
        })
        .collect()
}

struct Tables<S: Ops> {
    log: usize,
    tile: usize,
    low: Vec<S::Record>,
    high: Vec<S::Record>,
    delta: S::Col,
}

impl<S: Ops> Tables<S> {
    fn new(log: usize, tile: usize, r: usize) -> Self {
        assert!((4..=20).contains(&log));
        assert!(tile >= 4 && tile <= log && tile.is_multiple_of(2));
        assert!((1..=log - 2).contains(&r));
        let low = records::<S>(0, 1 << r);
        let high = if r == log - 2 {
            Vec::new()
        } else {
            records::<S>(r, 1 << (log - 2 - r))
        };
        Self {
            log,
            tile,
            low,
            high,
            delta: S::delta(),
        }
    }
    fn bytes(&self) -> usize {
        (self.low.len() + self.high.len()) * size_of::<S::Record>() + size_of::<S::Col>()
    }

    fn forward(&self, x: &mut [S::Field]) {
        assert_eq!(x.len(), 1 << self.log);
        if !self.log.is_multiple_of(2) {
            let (l, r) = x.split_at_mut(x.len() / 2);
            for (a, b) in l.iter().zip(r) {
                *b += *a;
            }
        }
        let v = S::cells(x);
        if self.high.is_empty() {
            self.transform::<false>(v)
        } else {
            self.transform::<true>(v)
        }
    }

    fn transform<const SPLIT: bool>(&self, v: &mut [S::Cell]) {
        let w = 1 << (self.tile - usize::from(S::NARROW));
        let log = self.log & !1;
        for i in (self.tile..log).step_by(2).rev() {
            self.layer::<SPLIT>(v, i, 0);
        }
        for (j, chunk) in v.chunks_exact_mut(w).enumerate() {
            for i in (0..self.tile).step_by(2).rev() {
                self.layer::<SPLIT>(chunk, i, j << (self.tile - i - 2));
            }
        }
    }

    #[inline]
    fn layer<const SPLIT: bool>(&self, v: &mut [S::Cell], i: usize, base: usize) {
        let size = 1 << (i + 2 - usize::from(S::NARROW));
        let count = v.len() / size;
        let segment = count.min(self.low.len());
        let index = base & (self.low.len() - 1);
        // Both count and table length are powers of two. Base is a
        // multiple of count, so a shorter segment never crosses a row.
        let lo = &self.low[index..][..segment];
        let first = base / self.low.len();
        for (s, data) in v.chunks_exact_mut(size * segment).enumerate() {
            let hi = if SPLIT { self.high[first + s] } else { lo[0] };
            if i == 0 {
                leaf::<S, SPLIT>(data, lo, hi, self.delta);
            } else {
                interior::<S, SPLIT>(data, lo, hi, self.delta, base == 0 && s == 0, size / 4);
            }
        }
    }
}

macro_rules! expose {
    ($name:ident,$op:ty,$f:ty) => {
        /// A serial radix-four plan for normalized Cantor coefficients.
        pub(super) struct $name(Tables<$op>);
        impl $name {
            /// Prepares the public unshifted Cantor prefix with a factor split.
            pub(super) fn new(log: usize, tile: usize, low_bits: usize) -> Self {
                Self(Tables::new(log, tile, low_bits))
            }
            /// Combined table payload and child delta, excluding descriptors.
            pub(super) fn bytes(&self) -> usize {
                self.0.bytes()
            }
            /// Evaluates one normalized input in place with constant scratch.
            pub(super) fn forward(&self, x: &mut [$f]) {
                self.0.forward(x)
            }
        }
    };
}
expose!(Packed64, Narrow, F);
expose!(Prepared128, Full<Prepared>, G);
expose!(Runtime128, Full<Runtime>, G);
