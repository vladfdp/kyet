//! Portable model of the spaced-bit shader, checked before and after reduction.

use kyet_field::Binary64;

// Independent schoolbook product, retaining all coefficients.
fn polynomial(a: u64, b: u64) -> u128 {
    let mut result = 0;
    for bit in 0..64 {
        if b >> bit & 1 == 1 {
            result ^= u128::from(a) << bit;
        }
    }
    result
}

fn remainder(mut x: u128) -> u64 {
    for bit in (64..128).rev() {
        if x >> bit & 1 == 1 {
            x ^= ((1u128 << 64) | 0x1b) << (bit - 64);
        }
    }
    x as u64
}

// Model both the low multiply and mulhi instructions used in MSL.
fn partial(a: u32, b: u32) -> u64 {
    let lanes = 0x1111_1111;
    let (mut lo, mut hi) = (0, 0);
    for i in 0..4 {
        for j in 0..4 {
            let x = a & (lanes << i);
            let y = b & (lanes << j);
            let mask = lanes << ((i + j) % 4);
            lo ^= x.wrapping_mul(y) & mask;
            hi ^= ((u64::from(x) * u64::from(y)) >> 32) as u32 & mask;
        }
    }
    let product = u64::from(lo) | (u64::from(hi) << 32);
    assert_eq!(u128::from(product), polynomial(a.into(), b.into()));
    product
}

fn check_pair(a: u64, b: u64) {
    let (al, ah) = (a as u32, (a >> 32) as u32);
    let (bl, bh) = (b as u32, (b >> 32) as u32);
    let lo = partial(al, bl);
    let hi = partial(ah, bh);
    let mid = partial(al ^ ah, bl ^ bh) ^ lo ^ hi;
    let raw = u128::from(lo) ^ (u128::from(mid) << 32) ^ (u128::from(hi) << 64);
    assert_eq!(raw, polynomial(a, b));
    let expected = Binary64::from_bits(a).unwrap() * Binary64::from_bits(b).unwrap();
    assert_eq!(remainder(raw), expected.to_bits());
}

#[test]
fn spaced_partials_and_karatsuba_preserve_every_coefficient() {
    let edges = [0, 1, 1 << 31, 1 << 32, 1 << 63, u64::MAX];
    for a in edges {
        for b in edges {
            check_pair(a, b);
        }
    }
    for i in 0..64 {
        for j in 0..64 {
            check_pair(1 << i, 1 << j);
        }
    }
    let mut state = 42u64;
    let mut next = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let y = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        y ^ (y >> 31)
    };
    for _ in 0..1000 {
        check_pair(next(), next());
    }
}
