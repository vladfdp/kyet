//! Check the CPU oracle used by the GPU comparisons without PMULL, tables
//! or the field crate's reduction code on the expected side.
use kyet_field::{Binary64, Quadratic128};
use kyet_polynomial::MultilinearEvaluationPolynomial as Table;

const H: u64 = 1 << 63;
const D: u64 = 0xc000_0000_0000_005a;

fn base(bits: u64) -> Binary64 {
    Binary64::from_bits(bits).unwrap()
}

fn extension(a: u64, b: u64) -> Quadratic128 {
    Quadratic128::new(base(a), base(b))
}

// Polynomial long division clears one leading coefficient at a time.
fn remainder(mut product: u128) -> u64 {
    const MODULUS: u128 = (1 << 64) | 0x1b;
    for degree in (64..128).rev() {
        if product & (1u128 << degree) != 0 {
            product ^= MODULUS << (degree - 64);
        }
    }
    product as u64
}

fn product(a: u64, b: u64) -> u64 {
    let mut raw = 0;
    for i in 0..64 {
        if b & (1 << i) != 0 {
            raw ^= u128::from(a) << i;
        }
    }
    remainder(raw)
}

// Schoolbook multiplication in Y, reducing Y² to 1 + XY.
fn extension_product(a: u64, b: u64, c: u64, d: u64) -> Quadratic128 {
    let bd = product(b, d);
    extension(
        product(a, c) ^ bd,
        product(a, d) ^ product(b, c) ^ product(bd, 2),
    )
}

fn check_fold(words: &[u64], r: (u64, u64), expected: &[Quadratic128]) {
    let inputs = Table::from_evaluations(words.iter().copied().map(base).collect()).unwrap();
    let actual = inputs.fold_ext(extension(r.0, r.1)).unwrap();
    assert_eq!(actual.evaluations(), expected);

    // Evaluate the two Lagrange terms separately at r.
    for (pair, &value) in words.chunks_exact(2).zip(expected) {
        let [a, b] = [pair[0], pair[1]];
        assert_eq!(
            value,
            extension(
                product(a, r.0 ^ 1) ^ product(b, r.0),
                product(a, r.1) ^ product(b, r.1),
            )
        );
    }
}

#[test]
fn shared_vectors() {
    assert_eq!(remainder(1 << 64), 0x1b);
    assert_eq!(remainder(1 << 126), D);
    assert_eq!(remainder(1 << 127), 0x8000_0000_0000_00af);
    check_fold(
        &[0, H, 1, 3],
        (2, H),
        &[extension(0x1b, D), extension(5, 0x1b)],
    );
    check_fold(&[0, 1, 1, 0], (2, H), &[extension(2, H), extension(3, H)]);
    check_fold(&[1, 3], (0, 1), &[extension(1, 2)]);
}

#[test]
fn all_degree_pairs_and_word_boundaries() {
    let edges = [0, 1, 1 << 31, 1 << 32, H, u64::MAX];
    let inputs: Vec<_> = edges
        .into_iter()
        .chain((0..64).map(|i| 1u64 << i))
        .collect();
    for &a in &inputs {
        for &b in &inputs {
            assert_eq!(base(a) * base(b), base(product(a, b)));
            assert_eq!(
                extension(a, b) * extension(b, a),
                extension_product(a, b, b, a)
            );
        }
    }
}

#[test]
fn seeded_mixed_and_extension_products() {
    // xorshift64, seed 42. Each batch shares one challenge.
    let mut state = 42u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..8 {
        let (c, d) = (next(), next());
        let mut words = Vec::new();
        let mut expected = Vec::new();
        for _ in 0..128 {
            let (a, b) = (next(), next());
            assert_eq!(base(a) * base(b), base(product(a, b)));
            assert_eq!(
                extension(a, b) * extension(c, d),
                extension_product(a, b, c, d)
            );
            words.extend([a, b]);
            expected.push(extension(a ^ product(a ^ b, c), product(a ^ b, d)));
        }
        check_fold(&words, (c, d), &expected);
    }
}
