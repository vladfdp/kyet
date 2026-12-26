//! Direct GPU checks of products and their unreduced partial products.

use crate::{MetalContext, dispatch::Job, fold::coordinates};
use kyet_field::{Binary64, Quadratic128};

// Schoolbook polynomial multiplication before reduction.
fn raw(a: u64, b: u64) -> u128 {
    let mut result = 0;
    for i in 0..64 {
        if (b >> i) & 1 != 0 {
            result ^= u128::from(a) << i;
        }
    }
    result
}

fn operands() -> Vec<[u64; 4]> {
    let edges = [0, 1, 1 << 31, 1 << 32, 1 << 63, u64::MAX];
    let mut pairs = Vec::new();
    for a in edges {
        for b in edges {
            pairs.push([a, b, b, a]);
        }
    }
    // Covers all 64×64 base pairs as well as both extension coordinates.
    for i in 0..128 {
        for j in 0..128 {
            let mut words = [0; 4];
            words[i / 64] = 1 << (i % 64);
            words[2 + j / 64] = 1 << (j % 64);
            pairs.push(words);
        }
    }
    let mut state = 42u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..1000 {
        pairs.push([next(), next(), next(), next()]);
    }
    pairs
}

#[test]
#[ignore = "requires an Apple GPU"]
fn partial_raw_reduced_and_extension_products() {
    let mut gpu = MetalContext::new().unwrap();
    let pairs = operands();
    let mut src = gpu.alloc(pairs.len() * 32, false).unwrap();
    src.words_mut().copy_from_slice(pairs.as_flattened());
    // Each probe writes seven uint4 vectors, or fourteen 64-bit words.
    let dst = gpu.alloc(pairs.len() * 112, false).unwrap();
    gpu.submit(&[Job {
        name: "product_probe",
        buffers: [Some(&src), Some(&dst), None],
        params: &[],
        threads: pairs.len(),
        group: 0,
    }])
    .unwrap();

    let base = |x| Binary64::from_bits(x).unwrap();
    for (i, [a, u, b, v]) in pairs.into_iter().enumerate() {
        let al = a & 0xffff_ffff;
        let bl = b & 0xffff_ffff;
        let ah = a >> 32;
        let bh = b >> 32;
        let full = raw(a, b);
        let reduced = (base(a) * base(b)).to_bits();
        let lhs = Quadratic128::new(base(a), base(u));
        let rhs = Quadratic128::new(base(b), base(v));
        let [c, d] = coordinates(lhs * rhs);
        let expected = [
            raw(al, bl) as u64,
            raw(ah, bh) as u64,
            raw(al ^ ah, bl ^ bh) as u64,
            reduced,
            full as u64,
            (full >> 64) as u64,
            reduced,
            reduced,
            c,
            d,
            c,
            d,
            c,
            d,
        ];
        assert_eq!(&dst.words()[14 * i..14 * (i + 1)], expected, "pair {i}");
    }
}
