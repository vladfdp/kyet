//! Dot-product variants use the ordinary dense evaluation as their oracle.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_field::{Binary64, Field, Quadratic128};
use kyet_metal::{DotKernel, Error, MetalContext};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};

const MODES: [DotKernel; 3] = [DotKernel::Grouped, DotKernel::Deferred, DotKernel::Split];

fn word(x: u64) -> Binary64 {
    Binary64::from_bits(x).unwrap()
}

#[test]
#[ignore = "requires an Apple GPU"]
fn all_dot_schedules_match_dense_folds_and_reuse() {
    let mut gpu = MetalContext::new().unwrap();
    let mut state = 42u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        word(state)
    };
    for (n, count, splits) in [
        (0usize, 3, &[0usize][..]),
        (4, 5, &[0, 1, 4]),
        (10, 3, &[4, 5, 6, 8, 10]),
        (16, 2, &[7, 8, 9]),
        (20, 4, &[8, 10]),
    ] {
        let tables: Vec<_> = (0..count)
            .map(|_| Table::from_evaluations((0..1usize << n).map(|_| next()).collect()).unwrap())
            .collect();
        let point: Vec<_> = (0..n).map(|_| Quadratic128::new(next(), next())).collect();
        let expected: Vec<_> = tables
            .iter()
            .map(|t| t.evaluate_ext(&point).unwrap())
            .collect();
        let batch = gpu.pack(&tables).unwrap();
        for &k in splits {
            let factor = gpu.prepare_factor(&point, k).unwrap();
            gpu.clear();
            for mode in MODES {
                let actual = gpu.evaluate_dot(&batch, &factor, mode).unwrap();
                assert_eq!(actual, expected, "n={n} k={k} {mode:?}");
                assert_eq!(gpu.retained_bytes(), 16 * count * (1 << (n - k)));
            }
        }
        assert_eq!(gpu.read(&batch).unwrap(), tables);
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn dot_rejects_foreign_factors_and_handles_extreme_limbs() {
    let mut gpu = MetalContext::new().unwrap();
    let other = MetalContext::new().unwrap();
    let edges = [0, 1, 1 << 31, 1 << 32, 1 << 63, u64::MAX];
    let tables: Vec<_> = edges
        .iter()
        .map(|&x| {
            let values = (0..256).map(|i| word(x ^ edges[i % edges.len()])).collect();
            Table::from_evaluations(values).unwrap()
        })
        .collect();
    let batch = gpu.pack(&tables).unwrap();
    let mut point = [Quadratic128::new(word(u64::MAX), word(1 << 63)); 8];
    let short = gpu.prepare_factor(&point[..7], 5).unwrap();
    let foreign = other.prepare_factor(&point, 8).unwrap();
    for mode in MODES {
        assert_eq!(gpu.evaluate_dot(&batch, &short, mode), Err(Error::Shape));
        assert_eq!(
            gpu.evaluate_dot(&batch, &foreign, mode),
            Err(Error::Context)
        );
    }
    for i in 0..=point.len() {
        let factor = gpu.prepare_factor(&point, 8).unwrap();
        let expected: Vec<_> = tables
            .iter()
            .map(|t| t.evaluate_ext(&point).unwrap())
            .collect();
        for mode in MODES {
            assert_eq!(gpu.evaluate_dot(&batch, &factor, mode).unwrap(), expected);
        }
        if i < point.len() {
            point[i] = if i % 2 == 0 {
                Quadratic128::ZERO
            } else {
                Quadratic128::ONE
            };
        }
    }
}
