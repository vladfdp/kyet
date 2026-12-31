//! Splitting Binary128 along the two coordinates of Quadratic128.

use super::{lazy::Lazy, plan::Plan64};
use core::arch::aarch64::*;
use kyet_field::{Binary64 as F, Binary128 as G, Field, Quadratic128 as Q};

type V = uint8x16_t;
type Words = [u128; 16];
type Matrix = [[[V; 2]; 16]; 16];

fn pack(x: Q) -> u128 {
    let (a, b) = x.into_components();
    u128::from(a.to_bits()) | (u128::from(b.to_bits()) << 64)
}
fn unpack(x: u128) -> Q {
    Q::new(
        F::from_bits(x as u64).unwrap(),
        F::from_bits((x >> 64) as u64).unwrap(),
    )
}

fn table(f: impl Fn(u128) -> u128) -> Box<Matrix> {
    let columns: [u128; 128] = core::array::from_fn(|i| f(1u128 << i));
    Box::new(core::array::from_fn(|i| {
        core::array::from_fn(|j| {
            core::array::from_fn(|k| {
                let mut row = [0u8; 16];
                for v in 1usize..16 {
                    let bit = i * 8 + k * 4 + v.trailing_zeros() as usize;
                    row[v] = row[v & (v - 1)] ^ (columns[bit] >> (8 * j)) as u8;
                }
                // SAFETY: NEON is enabled and row contains 16 initialized bytes.
                unsafe { vld1q_u8(row.as_ptr()) }
            })
        })
    }))
}

#[inline(always)]
fn sum(a: V, b: V, c: V) -> V {
    // SAFETY: NEON is enabled. EOR3 is gated on SHA3.
    unsafe {
        #[cfg(target_feature = "sha3")]
        {
            veor3q_u8(a, b, c)
        }
        #[cfg(not(target_feature = "sha3"))]
        {
            veorq_u8(veorq_u8(a, b), c)
        }
    }
}

fn convert(table: &Matrix, input: Words) -> Words {
    let mut result = [0u128; 16];
    // SAFETY: four LD4/ST4 operations each handle 64 contiguous bytes
    // of their corresponding 256-byte array. All shuffles use registers.
    unsafe {
        let zero = vdupq_n_u8(0);
        let mut dst = [zero; 16];
        let groups: [[V; 4]; 4] = core::array::from_fn(|i| {
            let uint8x16x4_t(a, b, c, d) = vld4q_u8(input.as_ptr().add(4 * i).cast());
            [a, b, c, d]
        });
        for i in 0..4 {
            let [a, b, c, d] = groups.map(|x| x[i]);
            let (s, t) = (vuzp1q_u8(a, b), vuzp1q_u8(c, d));
            let (u, v) = (vuzp2q_u8(a, b), vuzp2q_u8(c, d));
            let bytes = [
                vuzp1q_u8(s, t),
                vuzp1q_u8(u, v),
                vuzp2q_u8(s, t),
                vuzp2q_u8(u, v),
            ];
            for (k, byte) in bytes.into_iter().enumerate() {
                let lo = vandq_u8(byte, vdupq_n_u8(15));
                let hi = vshrq_n_u8::<4>(byte);
                for (d, &[l, h]) in dst.iter_mut().zip(&table[i + 4 * k]) {
                    *d = sum(*d, vqtbl1q_u8(l, lo), vqtbl1q_u8(h, hi));
                }
            }
        }
        let mut out = [[zero; 4]; 4];
        for i in 0..4 {
            let [a, b, c, d] = [dst[i], dst[i + 4], dst[i + 8], dst[i + 12]];
            let (s, t) = (vzip1q_u8(a, c), vzip2q_u8(a, c));
            let (u, v) = (vzip1q_u8(b, d), vzip2q_u8(b, d));
            out[0][i] = vzip1q_u8(s, u);
            out[1][i] = vzip2q_u8(s, u);
            out[2][i] = vzip1q_u8(t, v);
            out[3][i] = vzip2q_u8(t, v);
        }
        for (i, [a, b, c, d]) in out.into_iter().enumerate() {
            vst4q_u8(
                result.as_mut_ptr().add(4 * i).cast(),
                uint8x16x4_t(a, b, c, d),
            );
        }
    }
    result
}

enum Method {
    Ordinary(Plan64),
    Redundant(Lazy),
}

/// Two coordinate transforms including both changes of representation.
pub(super) struct Split {
    method: Method,
    c0: Vec<F>,
    c1: Vec<F>,
    maps: Option<(Box<Matrix>, Box<Matrix>)>,
}

impl Split {
    /// Prepares reciprocal coordinate maps and two full working arrays.
    pub(super) fn new(m: usize, tile: usize, shuffle: bool) -> Self {
        assert!((4..=20).contains(&m));
        // This is a property of the selected roots and embeddings, not an
        // assumption about arbitrary Cantor chains in two representations.
        for j in 0..m {
            assert_eq!(
                G::CANTOR_BASIS[j].to_quadratic().into_components(),
                (F::CANTOR_BASIS[j], F::ZERO)
            );
        }
        Self {
            method: if tile == 0 {
                Method::Ordinary(Plan64::new(m, F::ZERO))
            } else {
                Method::Redundant(Lazy::new(m, tile))
            },
            c0: vec![F::ZERO; 1 << m],
            c1: vec![F::ZERO; 1 << m],
            maps: shuffle.then(|| {
                (
                    table(|x| pack(G::from_bits(x).unwrap().to_quadratic())),
                    table(|x| unpack(x).to_binary().to_bits()),
                )
            }),
        }
    }

    /// Returns the plan and work payload excluding static public lookup tables.
    pub(super) fn bytes(&self) -> usize {
        let plan = match &self.method {
            Method::Ordinary(p) => p.bytes(),
            Method::Redundant(p) => p.bytes(),
        };
        let map = if self.maps.is_some() {
            2 * size_of::<Matrix>()
        } else {
            0
        };
        plan + map + 2 * size_of::<F>() * self.c0.len()
    }

    /// Transforms one Binary128 array in place. The non-shuffle mode requires public coefficients.
    pub(super) fn run(&mut self, data: &mut [G]) {
        assert_eq!(data.len(), self.c0.len());
        let a = self.c0.as_chunks_mut::<16>().0;
        let b = self.c1.as_chunks_mut::<16>().0;
        for ((x, y), z) in a.iter_mut().zip(b).zip(data.as_chunks::<16>().0) {
            let w = match &self.maps {
                Some((to, _)) => convert(to, z.map(G::to_bits)),
                None => z.map(|x| pack(x.to_quadratic_public())),
            };
            *x = w.map(|q| F::from_bits(q as u64).unwrap());
            *y = w.map(|q| F::from_bits((q >> 64) as u64).unwrap());
        }
        for part in [&mut self.c0, &mut self.c1] {
            match &mut self.method {
                Method::Ordinary(p) => p.forward(part),
                Method::Redundant(p) => p.run(part),
            }
        }
        let a = self.c0.as_chunks::<16>().0;
        let b = self.c1.as_chunks::<16>().0;
        for ((x, y), z) in a.iter().zip(b).zip(data.as_chunks_mut::<16>().0) {
            let w: Words = core::array::from_fn(|i| pack(Q::new(x[i], y[i])));
            *z = match &self.maps {
                Some((_, from)) => convert(from, w).map(|p| G::from_bits(p).unwrap()),
                None => w.map(|q| unpack(q).to_binary_public()),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_matrix_column() {
        let to = table(|x| pack(G::from_bits(x).unwrap().to_quadratic()));
        let from = table(|x| unpack(x).to_binary().to_bits());
        for i in 0..128 {
            let v = core::array::from_fn(|j| 1u128 << ((i + j) % 128));
            let expected = v.map(|x| pack(G::from_bits(x).unwrap().to_quadratic()));
            assert_eq!(convert(&to, v), expected);
            assert_eq!(convert(&from, expected), v);
        }
    }
}
