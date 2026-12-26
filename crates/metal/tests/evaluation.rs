//! Differential tests of ordered GPU passes and synchronous CPU handoff.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_field::{Binary64, Field, Quadratic128};
use kyet_metal::{Error, Evaluation, Layout, MetalContext};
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

fn evaluate(tables: &[Table<Binary64>], point: &[Quadratic128]) -> Vec<Quadratic128> {
    tables
        .iter()
        .map(|t| t.evaluate_ext(point).unwrap())
        .collect()
}

// Keep every ordinary fold in order, even the levels a fused kernel skips.
fn intermediates(tables: &[Table<Binary64>], point: &[Quadratic128]) -> Vec<Vec<Quadratic128>> {
    let mut stages = vec![vec![]; point.len()];
    for t in tables {
        let mut current = t.fold_ext(point[0]).unwrap();
        stages[0].extend_from_slice(current.evaluations());
        for i in 1..point.len() {
            current = current.fold(point[i]).unwrap();
            stages[i].extend_from_slice(current.evaluations());
        }
    }
    stages
}

#[test]
#[ignore = "requires an Apple GPU"]
fn all_layouts_match_every_live_slot_and_cpu_finish() {
    let mut gpu = MetalContext::new().unwrap();
    // The odd batch catches table-pitch mistakes and incomplete SIMD groups.
    for n in [1, 2, 6, 11] {
        let (tables, point) = fixture(3, n);
        let reference = intermediates(&tables, &point);
        let expected = evaluate(&tables, &point);
        let preserved = gpu.pack(&tables).unwrap();
        for layout in [
            Layout::Borrowed,
            Layout::Separate,
            Layout::Compact,
            Layout::Strided,
        ] {
            let config = Evaluation {
                layout,
                ..Default::default()
            };
            let packed = gpu.pack(&tables).unwrap();
            let stages = gpu.stages(packed, &point, config).unwrap();
            assert_eq!(stages, reference, "{layout:?}, n={n}");
            for remaining in 0..n {
                let config = Evaluation {
                    remaining,
                    ..config
                };
                let result = if layout == Layout::Borrowed {
                    gpu.trial(&preserved, &point, config)
                } else {
                    let packed = gpu.pack(&tables).unwrap();
                    gpu.trial_owned(packed, &point, config)
                };
                assert_eq!(
                    result.unwrap(),
                    expected,
                    "{layout:?}, n={n}, remaining={remaining}"
                );
            }
            assert_eq!(gpu.read(&preserved).unwrap(), tables);
        }
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn fusion_retains_exact_second_table_and_terminal_scalars() {
    let mut gpu = MetalContext::new().unwrap();
    for n in [2, 5, 11] {
        let (tables, point) = fixture(3, n);
        let reference = intermediates(&tables, &point);
        let expected = evaluate(&tables, &point);
        let preserved = gpu.pack(&tables).unwrap();
        for early in [false, true] {
            let first = if early { 2 } else { 1 };
            for tail in 0..=(n - first).min(9) {
                let config = Evaluation {
                    early,
                    tail,
                    ..Default::default()
                };
                let packed = gpu.pack(&tables).unwrap();
                let stages = gpu.stages(packed, &point, config).unwrap();
                let mut wanted = reference[first - 1..n - tail].to_vec();
                if tail != 0 {
                    wanted.push(expected.clone());
                }
                assert_eq!(stages, wanted, "n={n}, early={early}, tail={tail}");
                assert_eq!(gpu.trial(&preserved, &point, config).unwrap(), expected);
            }
        }
        assert_eq!(gpu.read(&preserved).unwrap(), tables);
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn repeated_borrowed_and_owned_calls_survive_scratch_changes() {
    let mut gpu = MetalContext::new().unwrap();
    for (batch, n) in [(1, 0), (3, 1), (4, 12), (1, 4), (5, 10), (3, 0)] {
        let (tables, mut point) = fixture(batch, n);
        let packed = gpu.pack(&tables).unwrap();
        for private in [false, true, false] {
            let expected = evaluate(&tables, &point);
            assert_eq!(gpu.evaluate_ext(&packed, &point).unwrap(), expected);
            if n >= 2 {
                let config = Evaluation {
                    private,
                    separate_output: true,
                    ..Default::default()
                };
                assert_eq!(gpu.trial(&packed, &point, config).unwrap(), expected);
            }
            assert_eq!(gpu.read(&packed).unwrap(), tables);
            point.reverse();
        }
        assert_eq!(
            gpu.evaluate_ext_owned(packed, &point).unwrap(),
            evaluate(&tables, &point)
        );
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn invalid_calls_leave_borrowed_batch_usable() {
    let mut gpu = MetalContext::new().unwrap();
    let mut other = MetalContext::new().unwrap();
    let (tables, point) = fixture(3, 5);
    let packed = gpu.pack(&tables).unwrap();
    assert_eq!(other.evaluate_ext(&packed, &point), Err(Error::Context));
    assert_eq!(gpu.evaluate_ext(&packed, &point[..4]), Err(Error::Shape));
    assert_eq!(
        gpu.evaluate_ext(&packed, &[Quadratic128::ZERO; 6]),
        Err(Error::Shape)
    );
    let invalid = Evaluation {
        early: true,
        tail: 4,
        ..Default::default()
    };
    assert_eq!(gpu.trial(&packed, &point, invalid), Err(Error::Shape));
    let mut vertex = vec![Quadratic128::ZERO; 5];
    vertex[0] = Quadratic128::ONE;
    vertex[3] = Quadratic128::ONE;
    let expected: Vec<_> = tables
        .iter()
        .map(|t| Quadratic128::new(t.evaluations()[9], Binary64::ZERO))
        .collect();
    assert_eq!(gpu.evaluate_ext(&packed, &vertex).unwrap(), expected);
    assert_eq!(gpu.read(&packed).unwrap(), tables);
}

#[test]
#[ignore = "requires an Apple GPU"]
fn retained_storage_matches_live_schedule_after_a_single_call() {
    let mut gpu = MetalContext::new().unwrap();
    let (tables, point) = fixture(3, 10);
    let expected = evaluate(&tables, &point);
    let s = 8 * tables.len() * tables[0].evaluations().len();
    for (layout, bytes) in [
        (Layout::Separate, 2 * s),
        (Layout::Compact, s + s / 2),
        (Layout::Strided, s),
    ] {
        gpu.clear();
        let packed = gpu.pack(&tables).unwrap();
        let config = Evaluation {
            layout,
            ..Default::default()
        };
        assert_eq!(gpu.trial_owned(packed, &point, config).unwrap(), expected);
        assert_eq!(gpu.retained_bytes(), bytes);
    }
    let preserved = gpu.pack(&tables).unwrap();
    for (private, separate_output) in [(false, false), (false, true), (true, true)] {
        gpu.clear();
        let config = Evaluation {
            private,
            separate_output,
            ..Default::default()
        };
        let final_bytes = if separate_output {
            16 * tables.len()
        } else {
            0
        };
        for _ in 0..2 {
            assert_eq!(gpu.trial(&preserved, &point, config).unwrap(), expected);
            assert_eq!(gpu.retained_bytes(), s + s / 2 + final_bytes);
        }
    }
}
#[test]
#[ignore = "requires an Apple GPU"]
fn one_pass_and_rust_table_reuse_preserve_validation_and_results() {
    let mut gpu = MetalContext::new().unwrap();
    let mut other = MetalContext::new().unwrap();
    assert_eq!(gpu.evaluate_tables(&[], &[]), Err(Error::Shape));
    for (b, n) in [
        (1, 0),
        (1, 16),
        (2, 16),
        (3, 16),
        (4, 16),
        (5, 16),
        (2, 15),
        (2, 17),
    ] {
        let (tables, mut point) = fixture(b, n);
        gpu.clear();
        let packed = gpu.pack(&tables).unwrap();
        assert_eq!(other.evaluate_ext(&packed, &point), Err(Error::Context));
        let bad = vec![Quadratic128::ZERO; n + 1];
        assert_eq!(gpu.evaluate_ext(&packed, &bad), Err(Error::Shape));
        assert_eq!(gpu.evaluate_tables(&tables, &bad), Err(Error::Shape));
        for _ in 0..2 {
            assert_eq!(
                gpu.evaluate_ext(&packed, &point).unwrap(),
                evaluate(&tables, &point)
            );
            assert_eq!(gpu.read(&packed).unwrap(), tables);
            point.reverse();
        }
        gpu.release(packed).unwrap();
        let retained = gpu.retained_bytes();
        if n == 16 && b <= 4 {
            assert_eq!(retained, (8 * b << n) + 8192 + 2048 * b);
        }
        assert_eq!(
            gpu.evaluate_tables(&tables, &point).unwrap(),
            evaluate(&tables, &point)
        );
        assert_eq!(gpu.retained_bytes(), retained);
    }
}
