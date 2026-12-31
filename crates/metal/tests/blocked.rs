//! Differential and one-hot checks for blocked packed dot products.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_field::{Binary64, Field, Quadratic128};
use kyet_metal::{Error, MetalContext, evaluate_packed_cpu};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};

const VARIANTS: [usize; 5] = [8, 9, 10, 11, 12];

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn point(n: usize, state: &mut u64) -> Vec<Quadratic128> {
    (0..n)
        .map(|_| {
            Quadratic128::new(
                Binary64::from_bits(next(state)).unwrap(),
                Binary64::from_bits(next(state)).unwrap(),
            )
        })
        .collect()
}

// Expand each word independently, then bind adjacent entries on the CPU.
fn dense(words: &[u32], point: &[Quadratic128]) -> Vec<Quadratic128> {
    words
        .chunks_exact(1 << (point.len() - 5))
        .map(|table| {
            let entries = table
                .iter()
                .flat_map(|&word| {
                    (0..32).map(move |bit| {
                        if word & (1 << bit) == 0 {
                            Binary64::ZERO
                        } else {
                            Binary64::ONE
                        }
                    })
                })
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
fn blocked_tails_match_dense_and_overwrite_reused_storage() {
    let mut gpu = MetalContext::new().unwrap();
    let mut state = 309;
    // At n = 10, each table is exactly one 1,024-bit row. Larger tables
    // also exercise the high factor and consecutive table boundaries.
    for (n, batch) in [
        (10, 1),
        (10, 2),
        (10, 3),
        (10, 4),
        (10, 5),
        (10, 6),
        (10, 7),
        (10, 9),
        (10, 17),
        (10, 33),
        (10, 65),
        (10, 129),
        (11, 3),
        (13, 5),
        (16, 2),
    ] {
        let p = point(n, &mut state);
        let factor = gpu.prepare_factor(&p, 10).unwrap();
        let words: Vec<_> = (0..(batch << (n - 5)))
            .map(|_| next(&mut state) as u32)
            .collect();
        let expected = dense(&words, &p);
        let other_point = point(n, &mut state);
        let other = gpu.prepare_factor(&other_point, 10).unwrap();
        let other_expected = dense(&words, &other_point);
        assert_eq!(factor.evaluate_packed_cpu(&words).unwrap(), expected);
        assert_eq!(evaluate_packed_cpu(&words, &p, true).unwrap(), expected);
        let zero = vec![0; words.len()];
        let ones = vec![u32::MAX; words.len()];
        for variant in VARIANTS {
            gpu.clear();
            let result = gpu.evaluate_bits_variant(&words, &factor, variant).unwrap();
            assert_eq!(result, expected, "n={n} batch={batch} variant={variant}");
            let retained = gpu.retained_bytes();
            let transpose = if variant <= 10 { 16 * 1024 } else { 0 };
            assert_eq!(retained, 4 * words.len() + words.len() / 2 + transpose);
            // Force a new low map into any recycled transpose buffer.
            let changed = gpu.evaluate_bits_variant(&words, &other, variant).unwrap();
            assert_eq!(changed, other_expected);
            assert_eq!(gpu.retained_bytes(), retained);
            for (input, value) in [(&ones, Quadratic128::ONE), (&zero, Quadratic128::ZERO)] {
                let actual = gpu.evaluate_bits_variant(input, &factor, variant).unwrap();
                assert_eq!(
                    actual,
                    vec![value; batch],
                    "n={n} batch={batch} variant={variant}"
                );
                assert_eq!(gpu.retained_bytes(), retained);
            }
        }
    }
}

// A table with a single set bit evaluates to that vertex's indicator.
// This direct product uses neither the factor expansion nor the fold oracle.
fn indicator(index: usize, point: &[Quadratic128]) -> Quadratic128 {
    point
        .iter()
        .enumerate()
        .fold(Quadratic128::ONE, |acc, (i, &r)| {
            acc * if index & (1 << i) == 0 {
                Quadratic128::ONE + r
            } else {
                r
            }
        })
}

#[test]
#[ignore = "requires an Apple GPU"]
fn blocked_one_hot_columns_and_high_coordinates() {
    let mut gpu = MetalContext::new().unwrap();
    let mut state = 42;
    for n in [10usize, 13] {
        let indices: Vec<usize> = if n == 10 {
            (0..1024).collect()
        } else {
            vec![
                0, 1, 31, 32, 63, 64, 255, 511, 512, 1023, 1024, 1025, 2047, 2048, 4096, 7168, 8191,
            ]
        };
        let stride = 1 << (n - 5);
        let mut words = vec![0u32; indices.len() * stride];
        for (table, &index) in words.chunks_exact_mut(stride).zip(&indices) {
            table[index / 32] = 1 << (index % 32);
        }
        let p = point(n, &mut state);
        let expected: Vec<_> = indices.iter().map(|&i| indicator(i, &p)).collect();
        assert_eq!(dense(&words, &p), expected);
        assert_eq!(evaluate_packed_cpu(&words, &p, false).unwrap(), expected);
        let factor = gpu.prepare_factor(&p, 10).unwrap();
        for variant in VARIANTS {
            let actual = gpu.evaluate_bits_variant(&words, &factor, variant).unwrap();
            assert_eq!(actual, expected, "n={n} variant={variant}");
        }
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn blocked_rejects_foreign_factors_and_incomplete_tables_before_dispatch() {
    let mut gpu = MetalContext::new().unwrap();
    let other = MetalContext::new().unwrap();
    let p = [Quadratic128::ONE; 11];
    let factor = gpu.prepare_factor(&p, 10).unwrap();
    let wrong = gpu.prepare_factor(&p, 9).unwrap();
    let foreign = other.prepare_factor(&p, 10).unwrap();
    for variant in VARIANTS {
        for size in [0, 1, 31, 32, 63, 65, 96, 127, 129] {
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
    assert_eq!(gpu.retained_bytes(), 0);
    assert_eq!(gpu.gpu_seconds(), None);
}
