//! Packed inputs compared with dense CPU folding and independent bit selection.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_field::{Binary64, Field, Quadratic128};
use kyet_metal::{Error, MetalContext, evaluate_packed_cpu};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};

fn dense(words: &[u32], point: &[Quadratic128]) -> Vec<Quadratic128> {
    words
        .chunks_exact(1 << (point.len() - 5))
        .map(|table| {
            let entries = (0..1 << point.len())
                .map(|i| {
                    if table[i / 32] & (1 << (i % 32)) == 0 {
                        Binary64::ZERO
                    } else {
                        Binary64::ONE
                    }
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
fn packed_paths_match_dense_cpu_for_full_and_partial_rows_of_tables() {
    let mut gpu = MetalContext::new().unwrap();
    let mut state = 42u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for (n, batch) in [(10, 3), (11, 5), (16, 2), (20, 1)] {
        let words: Vec<_> = (0..batch << (n - 5)).map(|_| next() as u32).collect();
        let point: Vec<_> = (0..n)
            .map(|_| {
                Quadratic128::new(
                    Binary64::from_bits(next()).unwrap(),
                    Binary64::from_bits(next()).unwrap(),
                )
            })
            .collect();
        let expected = dense(&words, &point);
        gpu.clear();
        let factor = gpu.prepare_factor(&point, 10).unwrap();
        assert_eq!(factor.evaluate_packed_cpu(&words).unwrap(), expected);
        assert_eq!(factor.evaluate_panels_cpu(&words).unwrap(), expected);
        assert_eq!(gpu.evaluate_packed(&words, &point).unwrap(), expected);
        let prepared = gpu.evaluate_packed_prepared(&words, &factor).unwrap();
        assert_eq!(prepared, expected);
        assert_eq!(gpu.retained_bytes(), 4 * words.len() + words.len() / 2);

        // A pooled input must be completely overwritten on repeated calls.
        for (word, answer) in [(0, Quadratic128::ZERO), (u32::MAX, Quadratic128::ONE)] {
            let repeated = vec![word; words.len()];
            let values = gpu.evaluate_packed_prepared(&repeated, &factor).unwrap();
            assert_eq!(values, vec![answer; batch]);
            assert_eq!(factor.evaluate_packed_cpu(&repeated).unwrap(), values);
        }
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn packed_vertex_order_spans_words_simd_groups_and_the_last_high_weight() {
    let mut gpu = MetalContext::new().unwrap();
    for (n, index) in [
        (10, 0usize),
        (10, 31),
        (10, 32),
        (10, 1023),
        (11, 1024),
        (11, 1025),
        (26, (1 << 26) - 1),
    ] {
        let point: Vec<_> = (0..n)
            .map(|bit| {
                if index & (1 << bit) != 0 {
                    Quadratic128::ONE
                } else {
                    Quadratic128::ZERO
                }
            })
            .collect();
        let mut words = vec![0u32; 1 << (n - 5)];
        words[index / 32] = 1 << (index % 32);
        assert_eq!(
            gpu.evaluate_packed(&words, &point).unwrap(),
            [Quadratic128::ONE]
        );
        words[index / 32] ^= 3 << (index % 32 & !1);
        assert_eq!(
            gpu.evaluate_packed(&words, &point).unwrap(),
            [Quadratic128::ZERO]
        );
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn packed_shapes_and_identity_are_checked_before_launch() {
    let mut gpu = MetalContext::new().unwrap();
    let mut other = MetalContext::new().unwrap();
    let point = [Quadratic128::ONE; 27];
    let prepared = gpu.prepare_factor(&point[..11], 10).unwrap();
    for count in [0, 1, 31, 32, 63, 65, 127] {
        let words = vec![0; count];
        assert_eq!(gpu.evaluate_packed(&words, &point[..11]), Err(Error::Shape));
        assert_eq!(
            gpu.evaluate_packed_prepared(&words, &prepared),
            Err(Error::Shape)
        );
        assert_eq!(prepared.evaluate_packed_cpu(&words), Err(Error::Shape));
        assert_eq!(prepared.evaluate_panels_cpu(&words), Err(Error::Shape));
    }
    for n in [0, 9, 27] {
        assert_eq!(
            gpu.evaluate_packed(&[0; 32], &point[..n]),
            Err(Error::Shape)
        );
    }
    let wrong = gpu.prepare_factor(&point[..11], 9).unwrap();
    assert_eq!(
        gpu.evaluate_packed_prepared(&[0; 128], &wrong),
        Err(Error::Shape)
    );
    assert_eq!(wrong.evaluate_packed_cpu(&[0; 128]), Err(Error::Shape));
    assert_eq!(
        other.evaluate_packed_prepared(&[0; 64], &prepared),
        Err(Error::Context)
    );
    assert_eq!(gpu.gpu_seconds(), None);
    assert_eq!(other.gpu_seconds(), None);
}
#[test]
fn fresh_packed_cpu_matches_independent_dense_evaluation() {
    for n in [10usize, 11, 12, 16] {
        let words: Vec<u32> = (0..3 << (n - 5))
            .map(|i| (i as u32).wrapping_mul(0x9e3779b9))
            .collect();
        let point: Vec<_> = (0..n)
            .map(|i| Quadratic128::new(Binary64::from_bits(13 + i as u64).unwrap(), Binary64::ONE))
            .collect();
        let expected = dense(&words, &point);
        for panels in [false, true] {
            assert_eq!(
                evaluate_packed_cpu(&words, &point, panels).unwrap(),
                expected
            );
            assert_eq!(
                evaluate_packed_cpu(&words[1..], &point, panels),
                Err(Error::Shape)
            );
            assert_eq!(evaluate_packed_cpu(&words, &[], panels), Err(Error::Shape));
        }
    }
}
