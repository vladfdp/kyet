//! Differential checks of split equality weights and mixed dot products.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_field::{Binary64, ExtensionField, Field, Quadratic128};
use kyet_metal::{Error, MetalContext};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};

fn fixture(batch: usize, n: usize) -> (Vec<Table<Binary64>>, Vec<Quadratic128>) {
    let mut state = 42u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        Binary64::from_bits(state).unwrap()
    };
    let tables = (0..batch)
        .map(|_| Table::from_evaluations((0..1 << n).map(|_| next()).collect()).unwrap())
        .collect();
    let point = (0..n).map(|_| Quadratic128::new(next(), next())).collect();
    (tables, point)
}

#[test]
#[ignore = "requires an Apple GPU"]
fn repeated_factors_match_dense_folds_and_reuse_exact_scratch() {
    let mut gpu = MetalContext::new().unwrap();
    // Includes sub-SIMD and exact-width rows, multiple iterations per lane,
    // a singleton, and both empty halves of a nonconstant point.
    for (n, batch, splits) in [
        (0, 3, &[0][..]),
        (1, 3, &[0, 1]),
        (7, 5, &[0, 1, 4, 5, 6, 7]),
        (16, 2, &[5, 7, 8, 10, 16]),
        (16, 32, &[8]),
        (20, 4, &[9, 10]),
    ] {
        let (tables, point) = fixture(batch, n);
        let expected: Vec<_> = tables
            .iter()
            .map(|t| t.evaluate_ext(&point).unwrap())
            .collect();
        let packed = gpu.pack(&tables).unwrap();
        for &k in splits {
            gpu.clear();
            let rows = 1usize << (n - k);
            let factor = gpu.prepare_factor(&point, k).unwrap();
            assert_eq!(factor.bytes(), 16 * ((1 << k) + rows));
            assert_eq!(gpu.retained_bytes(), 0);
            let first = gpu.evaluate_factor_prepared(&packed, &factor).unwrap();
            assert_eq!(first, expected, "n={n}, k={k}, batch={batch}");
            assert_eq!(gpu.evaluate_factor(&packed, &point, k).unwrap(), expected);
            assert_eq!(gpu.retained_bytes(), 16 * batch * rows);
            // The same weights work with a different batch count.
            let one = gpu.pack(&tables[batch - 1..]).unwrap();
            let last = gpu.evaluate_factor_prepared(&one, &factor).unwrap();
            assert_eq!(last, expected[batch - 1..]);
        }
        assert_eq!(gpu.read(&packed).unwrap(), tables);
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn split_weights_select_the_correct_boolean_vertex() {
    let mut gpu = MetalContext::new().unwrap();
    let (tables, _) = fixture(3, 10);
    let batch = gpu.pack(&tables).unwrap();
    for index in [0, 1, 31, 32, 63, 64, 511, 512, 677, 1023] {
        let point: Vec<_> = (0..10)
            .map(|bit| {
                if index & (1 << bit) == 0 {
                    Quadratic128::ZERO
                } else {
                    Quadratic128::ONE
                }
            })
            .collect();
        let actual = gpu.evaluate_factor(&batch, &point, 6).unwrap();
        for (result, table) in actual.into_iter().zip(&tables) {
            assert_eq!(result, Quadratic128::embed(table.evaluations()[index]));
        }
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn invalid_factor_shapes_and_foreign_handles_fail_before_dispatch() {
    let mut gpu = MetalContext::new().unwrap();
    let mut other = MetalContext::new().unwrap();
    let (tables, point) = fixture(2, 6);
    let batch = gpu.pack(&tables).unwrap();
    let foreign = other.pack(&tables).unwrap();
    let factor = gpu.prepare_factor(&point, 3).unwrap();
    for (n, k) in [(6, 7), (0, usize::MAX), (32, 16), (21, 21), (21, 0)] {
        assert!(matches!(
            gpu.prepare_factor(&vec![Quadratic128::ZERO; n], k),
            Err(Error::Shape)
        ));
    }
    assert_eq!(
        gpu.evaluate_factor(&batch, &point[..5], 3),
        Err(Error::Shape)
    );
    let wrong = gpu.prepare_factor(&point[..5], 3).unwrap();
    assert_eq!(
        gpu.evaluate_factor_prepared(&batch, &wrong),
        Err(Error::Shape)
    );
    assert_eq!(
        other.evaluate_factor_prepared(&foreign, &factor),
        Err(Error::Context)
    );
    assert_eq!(
        gpu.evaluate_factor_prepared(&foreign, &factor),
        Err(Error::Context)
    );
    assert_eq!(gpu.gpu_seconds(), None);
    assert_eq!(other.gpu_seconds(), None);
}
