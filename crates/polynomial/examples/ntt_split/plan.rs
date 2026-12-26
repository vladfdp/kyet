//! Experimental radix-four affine maps on full-field coefficients.
//!
//! The expanded version applies the block matrix directly. The shared
//! version keeps a polynomial product unreduced across two dependent rows.

use kyet_field::{Binary64, Binary128, BinaryField};

#[path = "arm.rs"]
mod arm;
use arm::{Map64, Map128};

pub const SHARED: usize = 0;
pub const EXPANDED: usize = 1;
pub const STAGED: usize = 2;
pub const DIFFERENCE: usize = 3;
pub const UNDO: usize = 4;
pub const UNDO_EXPANDED: usize = 5;
pub const UNDO_STAGED: usize = 6;
pub const UNDO_DIFFERENCE: usize = 7;

pub trait Coefficients<F>: Copy {
    const COLUMNS: usize;
    fn new(t: F, l: F, r: F, mode: usize) -> Self;
    fn apply<const MODE: usize, const UNROLL: usize>(&self, chunk: &mut [F]);
    fn leaves<const MODE: usize>(data: &mut [F], maps: &[Self]);
}

struct Maps<F, T> {
    dim: usize,
    mode: usize,
    shift: F,
    rows: Vec<Vec<T>>,
    tile: usize,
}

impl<F: BinaryField, T: Coefficients<F>> Maps<F, T> {
    fn new(dim: usize, shift: F, basis: &[F], mode: usize, tile: usize) -> Self {
        assert!(dim < usize::BITS as usize && dim <= F::DEGREE);
        assert!(mode <= UNDO_DIFFERENCE);
        assert!(
            T::COLUMNS >= 6 || matches!(mode, SHARED | STAGED | UNDO | UNDO_STAGED),
            "requested formula needs expanded factors"
        );
        let mut origin = shift;
        let mut rows = Vec::with_capacity(dim / 2);
        for i in 0..dim / 2 {
            let count = 1usize << (dim - 2 * i - 2);
            let mut row = Vec::with_capacity(count);
            let mut l = origin;
            let mut t = origin.square() + origin;
            for j in 0..count {
                if j != 0 {
                    let k = j.trailing_zeros() as usize;
                    for &x in &basis[1..=k + 1] {
                        t += x;
                    }
                    for &x in &basis[2..=k + 2] {
                        l += x;
                    }
                }
                row.push(T::new(t, l, l + basis[1], mode));
            }
            rows.push(row);
            origin = origin.square() + origin;
            origin = origin.square() + origin;
        }
        // Every pair of levels begins at an even bit. A lone top level
        // therefore has twiddle w_(dim-1)(shift).
        Self {
            dim,
            mode,
            shift: origin,
            rows,
            tile: tile / 2,
        }
    }

    #[inline]
    fn run<const MODE: usize, const UNROLL: usize>(&self, data: &mut [F], width: usize) {
        assert!(
            matches!(MODE, SHARED | STAGED | UNDO | UNDO_STAGED) || MODE == self.mode,
            "incorrect prepared factors"
        );
        assert!(UNROLL >= 2 && UNROLL.is_multiple_of(2));
        assert!(width == 1 || width.is_multiple_of(4) && width > 0);
        assert_eq!(Some(data.len()), (1usize << self.dim).checked_mul(width));
        let top = |data: &mut [F]| {
            if self.dim.is_multiple_of(2) {
                return;
            }
            let (lo, hi) = data.split_at_mut(data.len() / 2);
            if self.shift.is_zero() {
                for (x, y) in lo.iter().zip(hi) {
                    *y += *x;
                }
            } else {
                for (x, y) in lo.iter_mut().zip(hi) {
                    if MODE >= UNDO {
                        *y += *x;
                    }
                    *x += y.mul_by_constant(self.shift);
                    if MODE < UNDO {
                        *y += *x;
                    }
                }
            }
        };
        if self.rows.is_empty() {
            return top(data);
        }
        let tile = self.rows.len().min(self.tile.max(1));
        let stride = width << (2 * tile);
        let stage = |chunk: &mut [F], index: usize, i: usize| {
            let h = (4 * width) << (2 * i);
            let start = (stride * index) / h;
            let maps = &self.rows[i][start..][..chunk.len() / h];
            if i == 0 && width == 1 {
                T::leaves::<MODE>(chunk, maps);
            } else {
                for (block, map) in chunk.chunks_exact_mut(h).zip(maps) {
                    map.apply::<MODE, UNROLL>(block);
                }
            }
        };
        if MODE < UNDO {
            top(data);
            for i in (tile..self.rows.len()).rev() {
                stage(data, 0, i);
            }
            for (index, chunk) in data.chunks_exact_mut(stride).enumerate() {
                for i in (0..tile).rev() {
                    stage(chunk, index, i);
                }
            }
        } else {
            for (index, chunk) in data.chunks_exact_mut(stride).enumerate() {
                for i in 0..tile {
                    stage(chunk, index, i);
                }
            }
            for i in tile..self.rows.len() {
                stage(data, 0, i);
            }
            top(data);
        }
    }

    fn bytes(&self) -> usize {
        self.rows.iter().map(|r| r.len() * size_of::<T>()).sum()
    }
}

macro_rules! planner {
    ($name:ident,$f:ty,$t:ty,$mode:ident,$unroll:literal,$tile:literal) => {
        pub struct $name(Maps<$f, $t>);
        impl $name {
            pub fn new(log_n: usize, shift: $f) -> Self {
                Self::configured(log_n, shift, $mode, $tile)
            }
            pub fn configured(log_n: usize, shift: $f, mode: usize, tile: usize) -> Self {
                Self(Maps::new(log_n, shift, &<$f>::CANTOR_BASIS, mode, tile))
            }
            pub fn run<const MODE: usize, const UNROLL: usize>(&self, data: &mut [$f]) {
                self.0.run::<MODE, UNROLL>(data, 1)
            }
            pub fn forward_batch(&mut self, data: &mut [$f], width: usize) {
                self.0.run::<$mode, $unroll>(data, width)
            }
            pub fn inverse_batch(&self, data: &mut [$f], width: usize) {
                self.0.run::<UNDO, $unroll>(data, width)
            }
            pub fn bytes(&self) -> usize {
                self.0.bytes()
            }
            pub fn forward(&mut self, values: &mut [$f]) {
                self.run::<$mode, $unroll>(values);
            }
        }
    };
}

planner!(Plan64, Binary64, Map64<2>, SHARED, 2, 12);
planner!(Plan128, Binary128, Map128<2>, SHARED, 2, 12);
planner!(Full64, Binary64, Map64<6>, SHARED, 2, 12);
planner!(Full128, Binary128, Map128<6>, SHARED, 2, 12);
