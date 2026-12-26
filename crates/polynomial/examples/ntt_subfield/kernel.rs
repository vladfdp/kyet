//! Experimental forward Cantor transforms on native and tower coordinates.
//!
//! Every level has a shared shift plus a prefix of one universal factor list.
//! An initial run of levels in a small subfield can be evaluated directly on
//! the packed tower bytes. Remaining levels operate in the polynomial basis.

use kyet_field::{Binary64, Binary128, BinaryField, Field, Tower8, Tower64, Tower128};

#[path = "neon.rs"]
pub(crate) mod neon;
use neon::Maps;

/// Selects the maximum subfield degree and a byte multiplication layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Strategy {
    /// All levels use the ordinary polynomial-basis arithmetic.
    Native,
    /// Apply byte maps only for factors in the degree-eight subfield.
    Byte,
    /// Use register permutations on packed degree-sixteen coordinates.
    Packed,
    /// Separate even and odd coordinates with NEON deinterleaving loads.
    Split,
    /// Include the final layers whose factors require degree 32.
    Extended,
    /// Keep a suffix of the levels in an L1-sized tile.
    Tile,
    /// Fuse pairs of levels whose factors belong to the byte field.
    Fused,
    /// Also fuse pairs of levels with degree-sixteen factors.
    Dual,
    /// Share the position-specific correction across a run of twiddles.
    Static,
    /// Specialize short rows at compile time, with one full tower word per pair.
    Short,
    /// Combine the two adjacent final 64-bit butterflies into one vector.
    Paired,
    /// Use degree-sixteen corrections from separate single-register lookups.
    Masked,
    /// Prepack degree-eight factors by groups of three and fuse all short rows.
    Fast,
}

impl Strategy {
    fn degree(self) -> usize {
        match self {
            Self::Native => 0,
            Self::Byte => 8,
            Self::Packed | Self::Split => 16,
            _ => 32,
        }
    }
}

struct Row<F> {
    shift: F,
    tower: u32,
    degree: usize,
}

struct Factors<F> {
    rows: Vec<Row<F>>,
    // The low seven block bits need one byte. Every other contribution
    // remains fixed over a contiguous group of 128 blocks.
    low: Vec<F>,
    high: Vec<F>,
    byte: Vec<u8>,
    wide: Vec<u32>,
    maps: Maps,
}

fn sums<F: Field>(basis: &[F]) -> Vec<F> {
    let mut list = vec![F::ZERO; 1 << basis.len()];
    for (i, &v) in basis.iter().enumerate() {
        let (lo, hi) = list.split_at_mut(1 << i);
        for (x, y) in lo.iter().zip(hi) {
            *y = *x + v;
        }
    }
    list
}

impl<F: BinaryField> Factors<F> {
    fn new(basis: &[F], mut shift: F, tower: impl Fn(F) -> u128) -> Self {
        let m = basis.len();
        assert!(m <= 24, "this experiment supports at most 2^24 rows");
        let directions = basis.get(1..).unwrap_or_default();
        let (left, right) = directions.split_at(7.min(directions.len()));
        let low = sums(left);
        let high = sums(right);
        let byte: Vec<_> = low
            .iter()
            .map(|&x| u8::try_from(tower(x)).unwrap())
            .collect();
        let wide = high
            .iter()
            .map(|&x| u32::try_from(tower(x)).unwrap())
            .collect();
        let rows = (0..m)
            .map(|i| {
                let t = tower(shift);
                let degree = [8, 16, 32]
                    .into_iter()
                    .find(|&d| m - i <= d && t >> d == 0)
                    .unwrap_or(F::DEGREE);
                let row = Row {
                    shift,
                    tower: t as u32,
                    degree,
                };
                shift += shift.square();
                row
            })
            .collect();
        let maps = Maps::new(&byte);
        Self {
            rows,
            low,
            high,
            byte,
            wide,
            maps,
        }
    }

    fn cutoff(&self, strategy: Strategy) -> usize {
        self.rows.partition_point(|r| r.degree > strategy.degree())
    }

    fn tower(&self, data: &mut [u8], row_bytes: usize, cut: usize, method: Strategy) {
        let mut m = self.rows.len();
        if m == cut {
            return;
        }
        if matches!(method, Strategy::Fast) {
            let outer = self.rows.partition_point(|r| r.degree > 8 || r.tower != 0);
            let remaining = row_bytes << outer;
            if outer < m && remaining.is_power_of_two() {
                self.maps.tiny(data, m - outer, remaining);
                m = outer;
                if m == cut {
                    return;
                }
            }
        }
        let tile = if method >= Strategy::Tile {
            (15usize.saturating_sub(row_bytes.ilog2() as usize)).clamp(cut, m)
        } else {
            cut
        };
        if tile == m {
            self.levels(data, row_bytes, cut, m, 0, method);
            return;
        }
        self.levels(data, row_bytes, tile, m, 0, method);
        if tile > cut {
            for (j, chunk) in data.chunks_exact_mut(row_bytes << tile).enumerate() {
                self.levels(chunk, row_bytes, cut, tile, j << tile, method);
            }
        }
    }

    fn levels(
        &self,
        data: &mut [u8],
        row_bytes: usize,
        cut: usize,
        mut i: usize,
        start: usize,
        method: Strategy,
    ) {
        while i > cut {
            i -= 1;
            let r = &self.rows[i];
            let h = row_bytes << i;
            let j = start >> (i + 1);
            let low = &self.byte[j & 127..];
            let high = &self.wide[j >> 7..];
            if i > cut && h.is_multiple_of(32) {
                let child = &self.rows[i - 1];
                if method >= Strategy::Fused && child.degree == 8 {
                    self.maps.byte_pair(
                        data,
                        h / 2,
                        r.tower as u8,
                        child.tower as u8,
                        &self.byte,
                        j,
                    );
                    i -= 1;
                    continue;
                }
                if method >= Strategy::Dual
                    && r.degree == 16
                    && child.degree == 16
                    && h.is_multiple_of(64)
                {
                    self.maps.word_pair(
                        data,
                        h / 2,
                        r.tower,
                        child.tower,
                        &self.byte,
                        &self.wide,
                        j,
                    );
                    i -= 1;
                    continue;
                }
            }
            if method >= Strategy::Short && h <= 64 {
                let task = neon::ShortRow {
                    data,
                    degree: r.degree,
                    base: r.tower,
                    low,
                    high,
                    masked: matches!(method, Strategy::Masked),
                };
                match h {
                    8 if task.data.len().is_multiple_of(32)
                        && !matches!(method, Strategy::Short) =>
                    {
                        self.maps.paired(task);
                        continue;
                    }
                    8 => {
                        self.maps.short::<8>(task);
                        continue;
                    }
                    16 => {
                        self.maps.short::<16>(task);
                        continue;
                    }
                    32 => {
                        self.maps.short::<32>(task);
                        continue;
                    }
                    64 => {
                        self.maps.short::<64>(task);
                        continue;
                    }
                    _ => {}
                }
            }
            match r.degree {
                8 => self.maps.byte_row(data, h, r.tower as u8, low),
                16 => self.maps.word_row(
                    data,
                    h,
                    r.tower,
                    low,
                    high,
                    !matches!(method, Strategy::Packed),
                ),
                32 if matches!(method, Strategy::Static) => {
                    self.maps.static_row(data, h, r.tower, low, high)
                }
                32 => self.maps.double_row(data, h, r.tower, low, high),
                _ => unreachable!(),
            }
        }
    }

    fn binary(&self, data: &mut [F], width: usize, cut: usize) {
        for i in (0..cut).rev() {
            let half = width << i;
            let shift = self.rows[i].shift;
            for (j, block) in data.chunks_exact_mut(2 * half).enumerate() {
                let t = shift + self.low[j & 127] + self.high[j >> 7];
                let (a, b) = block.split_at_mut(half);
                if F::HAS_SPECIALIZED_MUL_PAIR && half >= 2 && half.is_multiple_of(2) {
                    for (x, y) in a
                        .as_chunks_mut::<2>()
                        .0
                        .iter_mut()
                        .zip(b.as_chunks_mut::<2>().0)
                    {
                        let p = F::mul_pair(*y, t);
                        for k in 0..2 {
                            x[k] += p[k];
                            y[k] += x[k];
                        }
                    }
                } else {
                    for (x, y) in a.iter_mut().zip(b) {
                        *x += y.mul_by_constant(t);
                        *y += *x;
                    }
                }
            }
        }
    }
}

macro_rules! plan {
    ($name:ident, $base:ty, $tower:ty) => {
        /// Reusable affine Cantor plan with a caller-independent scratch buffer.
        pub struct $name {
            factors: Factors<$base>,
            n: usize,
            method: Strategy,
            tiny: bool,
            tower: Vec<$tower>,
            binary: Vec<$base>,
        }

        impl $name {
            /// Prepares an affine domain with 2^log_n entries. Maximum log_n is 24.
            pub fn new(log_n: usize, shift: $base) -> Self {
                Self::with_strategy(log_n, shift, Strategy::Fast)
            }

            /// Prepares the requested byte kernel and one-column scratch.
            pub fn with_strategy(log_n: usize, shift: $base, method: Strategy) -> Self {
                assert!(log_n <= 24);
                let n = 1 << log_n;
                let factors = Factors::new(&<$base>::CANTOR_BASIS[..log_n], shift, |x| {
                    x.to_tower().to_bits() as u128
                });
                let cut = factors.cutoff(method);
                Self {
                    factors,
                    n,
                    method,
                    tiny: log_n <= 8 && shift.is_zero() && method == Strategy::Fast,
                    tower: vec![<$tower>::ZERO; if cut < log_n { n } else { 0 }],
                    binary: vec![<$base>::ZERO; if cut > 0 { n } else { 0 }],
                }
            }

            /// Reserves reusable conversion scratch for an interleaved batch.
            pub fn reserve(&mut self, width: usize) {
                assert!(width > 0);
                let len = width.checked_mul(self.n).unwrap();
                if !self.tower.is_empty() {
                    self.tower.resize(len, <$tower>::ZERO);
                }
                if !self.binary.is_empty() {
                    self.binary.resize(len, <$base>::ZERO);
                }
            }

            /// Converts all packed tower coordinate words to their native bytes.
            fn bytes(data: &mut [$tower]) -> &mut [u8] {
                // SAFETY: Tower64 and Tower128 are transparent wrappers around
                // u64 and u128. All bit patterns are valid, and the same unique
                // borrow covers every byte for exactly the slice's lifetime.
                unsafe {
                    std::slice::from_raw_parts_mut(data.as_mut_ptr().cast(), size_of_val(data))
                }
            }

            /// Evaluates one normalized polynomial in the native binary basis.
            pub fn forward(&mut self, values: &mut [$base]) {
                self.forward_batch(values, 1)
            }

            /// Evaluates interleaved polynomials, including both coordinate maps.
            pub fn forward_batch(&mut self, values: &mut [$base], width: usize) {
                assert_eq!(values.len(), self.n.checked_mul(width).unwrap());
                self.reserve(width);
                let cut = self.factors.cutoff(self.method);
                if cut < self.factors.rows.len() {
                    <$base>::to_tower_slice(values, &mut self.tower).unwrap();
                    self.factors.tower(
                        Self::bytes(&mut self.tower),
                        width * size_of::<$base>(),
                        cut,
                        self.method,
                    );
                    <$tower>::to_binary_slice(&self.tower, values).unwrap();
                }
                self.factors.binary(values, width, cut);
            }

            /// Evaluates one polynomial in tower coordinates on the mapped domain.
            pub fn forward_tower(&mut self, values: &mut [$tower]) {
                if self.tiny {
                    assert_eq!(values.len(), self.n);
                    self.factors.maps.tiny(
                        Self::bytes(values),
                        self.factors.rows.len(),
                        size_of::<$tower>(),
                    );
                } else {
                    self.forward_tower_batch(values, 1);
                }
            }

            /// Evaluates tower-coordinate polynomials with the requested width.
            pub fn forward_tower_batch(&mut self, values: &mut [$tower], width: usize) {
                assert_eq!(values.len(), self.n.checked_mul(width).unwrap());
                self.reserve(width);
                let cut = self.factors.cutoff(self.method);
                self.factors.tower(
                    Self::bytes(values),
                    width * size_of::<$tower>(),
                    cut,
                    self.method,
                );
                if cut > 0 {
                    <$tower>::to_binary_slice(values, &mut self.binary).unwrap();
                    self.factors.binary(&mut self.binary, width, cut);
                    <$base>::to_tower_slice(&self.binary, values).unwrap();
                }
            }
        }
    };
}

plan!(Plan64, Binary64, Tower64);
plan!(Plan128, Binary128, Tower128);
