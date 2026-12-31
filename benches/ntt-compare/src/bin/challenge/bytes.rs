//! An exact tower-coordinate control using Binius64's packed Rijndael field.
//!
//! The first eight Cantor directions fit in Tower8. Multiplication by any
//! resulting twiddle acts on each tower byte independently. Tower and Rijndael
//! coordinates differ, so both maps run inside every timed transform.

use std::{arch::aarch64::*, sync::OnceLock};

use binius_field::{
    PackedField, PackedRijndael1x8b, PackedRijndael16x8b, PackedRijndael32x8b, PackedRijndael64x8b,
    Rijndael8b,
};
use binius_math::{
    BinarySubspace, FieldBuffer,
    ntt::{
        AdditiveNTT, NeighborsLastBreadthFirst, NeighborsLastSingleThread,
        domain_context::GenericPreExpanded,
    },
};
use bytemuck::Pod;
use kyet_field::{BinaryField, Field, Tower8};

use super::Runner;

#[derive(Clone, Copy)]
struct ByteMap {
    low: [u8; 16],
    high: [u8; 16],
}

impl ByteMap {
    fn new(table: &[u8; 256]) -> Self {
        let map = Self {
            low: std::array::from_fn(|i| table[i]),
            high: std::array::from_fn(|i| table[i << 4]),
        };
        let mut bytes = std::array::from_fn::<_, 256, _>(|i| i as u8);
        map.convert(&mut bytes);
        assert_eq!(&bytes, table);
        map
    }

    #[inline]
    fn apply<P: PackedField<Scalar = Rijndael8b> + Pod>(&self, data: &mut FieldBuffer<P>) {
        let len = 1 << data.log_len();
        let bytes = bytemuck::cast_slice_mut(data.as_mut());
        // The smallest input is 4 Tower64 words. Only the 64-byte packing
        // can have unused lanes in this suite.
        self.convert(if P::WIDTH > 32 {
            &mut bytes[..len]
        } else {
            bytes
        });
    }

    #[inline]
    fn convert(&self, bytes: &mut [u8]) {
        let (blocks, tail) = bytes.as_chunks_mut::<16>();
        assert!(tail.is_empty());
        // SAFETY: this module requires NEON. Both tables and every block have
        // exactly 16 valid bytes. The blocks are uniquely borrowed.
        unsafe {
            let low = vld1q_u8(self.low.as_ptr());
            let high = vld1q_u8(self.high.as_ptr());
            for block in blocks {
                let x = vld1q_u8(block.as_ptr());
                let a = vqtbl1q_u8(low, vandq_u8(x, vdupq_n_u8(15)));
                let b = vqtbl1q_u8(high, vshrq_n_u8::<4>(x));
                vst1q_u8(block.as_mut_ptr(), veorq_u8(a, b));
            }
        }
    }
}

struct Maps {
    into_rijndael: ByteMap,
    into_tower: ByteMap,
    directions: [u8; 256],
}

impl Maps {
    fn new() -> Self {
        // Evaluate the Rijndael polynomial basis at its first root in Tower8.
        let root = (0..=u8::MAX)
            .map(|x| Tower8::from_bits(x).unwrap())
            .find(|&x| {
                let x2 = x * x;
                let x4 = x2 * x2;
                x4 * x4 + x4 + x2 * x + x + Tower8::ONE == Tower8::ZERO
            })
            .unwrap();
        let mut tower = [0; 256];
        let mut aes = [0; 256];
        let mut power = Tower8::ONE;
        for i in 0..8 {
            for j in 0..1 << i {
                tower[(1 << i) | j] = tower[j] ^ power.to_bits();
            }
            power *= root;
        }
        for (i, &x) in tower.iter().enumerate() {
            aes[x as usize] = i as u8;
        }
        let embed = |x: u8| Tower8::from_bits(tower[x as usize]).unwrap();
        for x in 0..=u8::MAX {
            assert_eq!(aes[tower[x as usize] as usize], x);
            for y in 0..=u8::MAX {
                let product = Rijndael8b::new(x) * Rijndael8b::new(y);
                assert_eq!(embed(x) * embed(y), embed(u8::from(product)));
                assert_eq!(embed(x) + embed(y), embed(x ^ y));
            }
        }
        Self {
            into_rijndael: ByteMap::new(&aes),
            into_tower: ByteMap::new(&tower),
            directions: aes,
        }
    }
}

/// Adds Binius64's byte packings on one tower polynomial of 4 to 256 rows.
pub(super) fn add<'a, F: BinaryField + 'a, const N: usize>(
    runners: &mut Vec<Runner<'a, F>>,
    basis: &[F],
    bytes: fn(F) -> [u8; N],
) {
    static MAPS: OnceLock<Maps> = OnceLock::new();
    let maps = MAPS.get_or_init(Maps::new);
    assert!((2..=8).contains(&basis.len()) && matches!(N, 8 | 16));
    let directions = basis
        .iter()
        .map(|&x| {
            let word = bytes(x);
            assert!(word[1..].iter().all(|&b| b == 0));
            Rijndael8b::new(maps.directions[word[0] as usize])
        })
        .collect();
    // The bijection preserves the exact validated Cantor directions.
    let domain = BinarySubspace::new_unchecked(directions);
    let expand = || GenericPreExpanded::generate_from_subspace(&domain);

    macro_rules! breadth {
        ($packing:ty) => {
            register::<$packing, _, N>(
                runners,
                bytes,
                maps,
                NeighborsLastBreadthFirst {
                    domain_context: expand(),
                },
                "breadth",
            );
        };
    }
    breadth!(PackedRijndael1x8b);
    breadth!(PackedRijndael16x8b);
    // At one packed word or less Binius64 takes its own reference fallback.
    breadth!(PackedRijndael32x8b);
    breadth!(PackedRijndael64x8b);
    // M1 has native 16-byte multiplication. Include the default recursion
    // threshold (10) as well as neighboring depth-first schedules.
    for cut in [7, 9, 10, 12] {
        let mut plan = NeighborsLastSingleThread::new(expand());
        plan.log_base_len = cut;
        register::<PackedRijndael16x8b, _, N>(runners, bytes, maps, plan, &cut.to_string());
    }
}

fn register<'a, P: PackedField<Scalar = Rijndael8b> + Pod, F: BinaryField + 'a, const N: usize>(
    runners: &mut Vec<Runner<'a, F>>,
    bytes: fn(F) -> [u8; N],
    maps: &'static Maps,
    plan: impl AdditiveNTT<Field = Rijndael8b> + 'a,
    mode: &str,
) {
    let skip = N.ilog2() as usize;
    runners.push(Runner::new(
        format!("binius-byte-{}x-{mode}", P::WIDTH),
        "peer",
        move |input: &[F]| {
            // Same raw tower bytes in Binius-aligned storage. Binius64 can
            // reserve surplus lanes in the last word for very short inputs.
            let raw = input
                .iter()
                .copied()
                .flat_map(bytes)
                .map(Rijndael8b::new)
                .collect::<Vec<_>>();
            let data = FieldBuffer::<P>::from_values(&raw);
            assert_eq!(
                &bytemuck::cast_slice::<P, u8>(data.as_ref())[..raw.len()],
                bytemuck::cast_slice::<Rijndael8b, u8>(&raw)
            );
            data
        },
        move |mut data| {
            maps.into_rijndael.apply(&mut data);
            plan.forward_transform(data.as_mut_view(), 0, skip);
            maps.into_tower.apply(&mut data);
            data
        },
        move |data, expected| {
            data.iter_scalars()
                .map(u8::from)
                .eq(expected.iter().copied().flat_map(bytes))
        },
    ));
}
