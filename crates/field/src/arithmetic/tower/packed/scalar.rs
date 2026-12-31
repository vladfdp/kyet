//! Portable reference for packed tower butterflies.

use super::{Tower8, Tower64, Tower128, TowerButterflies, TowerRadix4};

#[derive(Clone, Copy)]
pub(super) struct Map([u8; 8]);

impl Map {
    pub(super) fn new(_: &TowerButterflies, x: Tower8) -> Self {
        Self(core::array::from_fn(|i| {
            (x * Tower8::from_bits(1 << i).unwrap()).to_bits()
        }))
    }
}

macro_rules! pass {
    ($field:ty,$word:ty,$name:ident) => {
        pub(super) fn $name<const INV: bool>(values: &mut [$field], factors: &[TowerRadix4]) {
            let pair = |x: &mut $field, y: &mut $field, m: Map| {
                if INV {
                    *y += *x;
                }
                // Replicate one column into the selected byte lanes. Each
                // byte of bits is zero or one, so multiplication by one
                // byte cannot carry into an adjacent lane.
                let mut product = 0;
                for (i, column) in m.0.into_iter().enumerate() {
                    let bits = (y.to_bits() >> i) & (<$word>::MAX / 255);
                    product ^= bits * <$word>::from(column);
                }
                *x += <$field>::from_bits(product).unwrap();
                if !INV {
                    *y += *x;
                }
            };
            let block = values.len() / factors.len();
            for (chunk, &TowerRadix4([p, q, r])) in values.chunks_exact_mut(block).zip(factors) {
                let (lo, hi) = chunk.split_at_mut(block / 2);
                let (a, b) = lo.split_at_mut(block / 4);
                let (c, d) = hi.split_at_mut(block / 4);
                for i in 0..block / 4 {
                    if INV {
                        pair(&mut a[i], &mut b[i], q);
                        pair(&mut c[i], &mut d[i], r);
                        pair(&mut a[i], &mut c[i], p);
                        pair(&mut b[i], &mut d[i], p);
                    } else {
                        pair(&mut a[i], &mut c[i], p);
                        pair(&mut b[i], &mut d[i], p);
                        pair(&mut a[i], &mut b[i], q);
                        pair(&mut c[i], &mut d[i], r);
                    }
                }
            }
        }
    };
}

pass!(Tower64, u64, pass64);
pass!(Tower128, u128, pass128);

macro_rules! tail {
    ($field:ty,$word:ty,$name:ident) => {
        pub(super) fn $name<const INV: bool, const MIX: bool>(
            values: &mut [$field],
            factors: &[TowerRadix4],
            v: Map,
        ) {
            // Broadcast each binary column into its selected byte lanes.
            let product = |x: $word, t: Map| {
                let mut value = 0;
                for (i, column) in t.0.into_iter().enumerate() {
                    let bits = (x >> i) & (<$word>::MAX / 255);
                    value ^= bits * <$word>::from(column);
                }
                value
            };
            for (chunk, &TowerRadix4([_, l, r])) in
                values.as_chunks_mut::<4>().0.iter_mut().zip(factors)
            {
                for ([x, y], map) in chunk.as_chunks_mut::<2>().0.iter_mut().zip([l, r]) {
                    if INV {
                        *y += *x;
                    }
                    let b = y.to_bits();
                    let mut p = product(b, map);
                    if MIX {
                        // Each pair of bytes (a,b) gains (v*b,v*a+b)
                        // because the generator times v equals one.
                        let odd = <$word>::MAX / 257 * 256;
                        let swapped = ((b & odd) >> 8) | ((b & !odd) << 8);
                        p ^= product(swapped, v) ^ (b & odd);
                    }
                    *x += <$field>::from_bits(p).unwrap();
                    if !INV {
                        *y += *x;
                    }
                }
            }
        }
    };
}

tail!(Tower64, u64, tail64);
tail!(Tower128, u128, tail128);
