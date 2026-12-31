//! Differential hardware checks for equality expansion and basis conversions.

#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_field::{Binary64, Binary128, ExtensionField, Field, Quadratic128, Tower64, Tower128};
use kyet_metal::{Direction, MetalContext};
use kyet_polynomial::equality_hypercube;

fn generator() -> impl FnMut() -> u64 {
    let mut x = 42u64;
    move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    }
}

fn base(x: u64) -> Binary64 {
    Binary64::from_bits(x).unwrap()
}

fn binary(words: &[u64]) -> Binary128 {
    Binary128::from_bits(u128::from(words[0]) | (u128::from(words[1]) << 64)).unwrap()
}

#[test]
#[ignore = "requires an Apple GPU"]
fn equality_preserves_every_vertex_and_weight() {
    let mut gpu = MetalContext::new().unwrap();
    let mut check = |point: &[Quadratic128]| {
        let weights = gpu.equality(point).unwrap();
        assert_eq!(weights, equality_hypercube(point).unwrap());
        let sum = weights.into_iter().fold(Quadratic128::ZERO, |a, b| a + b);
        assert_eq!(sum, Quadratic128::ONE);
    };
    check(&[]);
    for vertex in 0..16 {
        let point = [1, 2, 4, 8].map(|mask| {
            if vertex & mask == 0 {
                Quadratic128::ZERO
            } else {
                Quadratic128::ONE
            }
        });
        check(&point);
    }
    let mut next = generator();
    let mut point = Vec::new();
    for _ in 0..12 {
        point.push(Quadratic128::new(base(next()), base(next())));
        check(&point);
    }
    assert!(
        gpu.equality(&[Quadratic128::ONE; usize::BITS as usize])
            .is_err()
    );
}

fn identities<F: Field>(a: F, b: F) -> [F; 5] {
    [a, b, a + b, a * b, a.try_inverse().unwrap_or(F::ZERO)]
}

#[test]
#[ignore = "requires an Apple GPU"]
fn conversions_preserve_coordinates_products_and_embeddings() {
    use Direction::*;
    let mut gpu = MetalContext::new().unwrap();
    assert!(gpu.convert(BinaryToQuadratic, &[1], false).is_err());
    let mut next = generator();

    let mut small = Vec::new();
    let mut wide = Vec::new();
    for _ in 0..128 {
        let a = base(next());
        let b = base(next());
        small.extend(identities(a, b).map(Binary64::to_bits));
        for q in identities(
            Quadratic128::new(a, b),
            Quadratic128::new(base(next()), base(next())),
        ) {
            let (lo, hi) = q.into_components();
            wide.extend([lo.to_bits(), hi.to_bits()]);
        }
    }

    for public in [false, true] {
        let mut convert = |direction: Direction, input: &[u64]| {
            let mut expected = vec![0; input.len()];
            direction.cpu(input, &mut expected, false);
            let result = gpu.convert(direction, input, public).unwrap();
            assert_eq!(result, expected, "{direction:?} public={public}");
            result
        };

        // Include all basis vectors, zero, all ones and a partial final group.
        for (fwd, rev) in [
            (BinaryToTower, TowerToBinary),
            (QuadraticToBinary, BinaryToQuadratic),
        ] {
            let w = fwd.width();
            let mut words = vec![0; w * (64 * w + 3)];
            for i in 0..64 * w {
                words[i * w + i / 64] = 1 << (i % 64);
            }
            words[64 * w * w..64 * w * w + w].fill(u64::MAX);
            words[64 * w * w + w] = next();
            for (a, b) in [(fwd, rev), (rev, fwd)] {
                let image = convert(a, &words);
                assert_eq!(convert(b, &image), words);
            }
        }

        let tower = convert(BinaryToTower, &small);
        assert_eq!(convert(TowerToBinary, &tower), small);
        let binary_images = convert(QuadraticToBinary, &wide);
        assert_eq!(convert(BinaryToQuadratic, &binary_images), wide);

        for words in tower.chunks_exact(5) {
            let group: [_; 5] = std::array::from_fn(|i| Tower64::from_bits(words[i]).unwrap());
            assert_eq!(identities(group[0], group[1]), group);
        }
        for words in binary_images.chunks_exact(10) {
            let group: [_; 5] = std::array::from_fn(|i| binary(&words[2 * i..]));
            assert_eq!(identities(group[0], group[1]), group);
        }

        // Embed before or after changing the degree-64 basis.
        let constants: Vec<_> = small.iter().flat_map(|&x| [x, 0]).collect();
        let embedded = convert(QuadraticToBinary, &constants);
        for (&word, image) in tower.iter().zip(embedded.chunks_exact(2)) {
            let element = Tower64::from_bits(word).unwrap();
            assert_eq!(Tower128::embed(element).to_binary(), binary(image));
        }
    }
}
