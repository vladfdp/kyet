//! Fixed-access packed dot products against dense and native CPU controls.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_field::{Binary64, Field, Quadratic128};
use kyet_metal::{Error, MetalContext};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};

fn dense(words: &[u32], point: &[Quadratic128]) -> Vec<Quadratic128> {
    words
        .chunks_exact(1 << (point.len() - 5))
        .map(|table| {
            let entries = (0..1 << point.len())
                .map(|i| Binary64::from_bits(u64::from((table[i / 32] >> (i % 32)) & 1)).unwrap())
                .collect();
            Table::from_evaluations(entries)
                .unwrap()
                .evaluate_ext(point)
                .unwrap()
        })
        .collect()
}

#[test]
#[ignore = "requires an Apple GPU"]
fn all_dot_variants_match_folded_tables_and_packed_cpu() {
    let mut gpu = MetalContext::new().unwrap();
    let mut state = 42u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    // Exercise partial final groups for every row count per SIMD group.
    for (n, batch) in [(10, 1), (10, 3), (10, 31), (10, 33), (11, 5), (16, 2)] {
        let point: Vec<_> = (0..n)
            .map(|_| {
                Quadratic128::new(
                    Binary64::from_bits(next()).unwrap(),
                    Binary64::from_bits(next()).unwrap(),
                )
            })
            .collect();
        let factor = gpu.prepare_factor(&point, 10).unwrap();
        let words: Vec<_> = (0..(batch << (n - 5))).map(|_| next() as u32).collect();
        let expected = dense(&words, &point);
        assert_eq!(factor.evaluate_packed_cpu(&words).unwrap(), expected);
        for variant in 0..8 {
            gpu.clear();
            let result = gpu.evaluate_bits_variant(&words, &factor, variant).unwrap();
            assert_eq!(result, expected, "n={n} batch={batch} variant={variant}");
            let extra = if variant >= 6 { 16 * 1024 } else { 0 };
            assert_eq!(
                gpu.retained_bytes(),
                4 * words.len() + words.len() / 2 + extra
            );
            // Reuse every allocation on a new input and a different point.
            let zero = vec![0; words.len()];
            let ones = gpu.prepare_factor(&vec![Quadratic128::ONE; n], 10).unwrap();
            assert_eq!(
                gpu.evaluate_bits_variant(&zero, &ones, variant).unwrap(),
                vec![Quadratic128::ZERO; batch]
            );
            let mut last = zero;
            for table in last.chunks_exact_mut(1 << (n - 5)) {
                *table.last_mut().unwrap() = 1 << 31;
            }
            assert_eq!(
                gpu.evaluate_bits_variant(&last, &ones, variant).unwrap(),
                vec![Quadratic128::ONE; batch]
            );
        }
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn invalid_bitdot_shapes_variants_and_owners_fail_before_dispatch() {
    let mut gpu = MetalContext::new().unwrap();
    let other = MetalContext::new().unwrap();
    let point = [Quadratic128::ONE; 11];
    let factor = gpu.prepare_factor(&point, 10).unwrap();
    let foreign = other.prepare_factor(&point, 10).unwrap();
    let wrong = gpu.prepare_factor(&point, 9).unwrap();
    for variant in 0..8 {
        for size in [0, 31, 32, 63, 65, 127] {
            assert_eq!(
                gpu.evaluate_bits_variant(&vec![0; size], &factor, variant),
                Err(Error::Shape)
            );
        }
        assert_eq!(
            gpu.evaluate_bits_variant(&[0; 128], &wrong, variant),
            Err(Error::Shape)
        );
        assert_eq!(
            gpu.evaluate_bits_variant(&[0; 64], &foreign, variant),
            Err(Error::Context)
        );
    }
    for variant in [13, usize::MAX] {
        assert_eq!(
            gpu.evaluate_bits_variant(&[0; 64], &factor, variant),
            Err(Error::Shape)
        );
    }
    assert_eq!(gpu.gpu_seconds(), None);
}
