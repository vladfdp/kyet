//! Reuse the linear-map fixture stream on hardware and check rejected calls.

#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_field::{Binary64, ExtensionField, Field, Quadratic128};
use kyet_metal::{Error, Evaluation, Kernel, Layout, MetalContext, ProductKernel};
use kyet_polynomial::MultilinearEvaluationPolynomial as Table;

#[test]
#[ignore = "requires an Apple GPU"]
fn seeded_linear_products_and_folds() {
    // Match tests/linear.rs exactly, including the order of the field widths.
    let mut state = 42u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        Binary64::from_bits(state).unwrap()
    };
    let mut gpu = MetalContext::new().unwrap();
    let y = Quadratic128::new(Binary64::ZERO, Binary64::ONE);
    for _ in 0..8 {
        let r = Quadratic128::new(next(), next());
        for degree in [64, 128] {
            let mut sample = || {
                let lo = next();
                let hi = if degree == 64 { Binary64::ZERO } else { next() };
                Quadratic128::new(lo, hi)
            };
            let mut inputs = Vec::new();
            let mut differences = Vec::new();
            let mut products = Vec::new();
            let mut folds = Vec::new();
            for _ in 0..128 {
                let (a, b) = (sample(), sample());
                let d = a + b;
                let product = if degree == 64 {
                    r.mul_base(d.into_components().0)
                } else {
                    r * d
                };
                differences.push(d);
                products.push(product);
                folds.push(a + product);
                for value in [a, b] {
                    let (lo, hi) = value.into_components();
                    if degree == 64 {
                        inputs.push(lo);
                    } else {
                        // Binding [lo, lo + hi] at Y produces any (lo, hi).
                        // This gives the dense and fused kernels identical
                        // full-width operands for their second fold.
                        inputs.extend([lo, lo + hi]);
                    }
                }
            }

            // The product kernels take complete rows of factors.
            let mut factors = differences.clone();
            factors.extend([r; 128]);
            for kernel in [
                ProductKernel::Reference32,
                ProductKernel::Reference64,
                ProductKernel::Karatsuba,
            ] {
                let actual = gpu.extension_products(&factors, 128, kernel).unwrap();
                assert_eq!(actual, products);
                for (&d, &p) in differences.iter().zip(&actual) {
                    assert_eq!(d + p, d * (Quadratic128::ONE - r));
                }
            }

            if degree == 64 {
                use Kernel::*;
                let table = Table::from_evaluations(inputs).unwrap();
                let source = std::slice::from_ref(&table);
                let batch = gpu.pack(source).unwrap();
                for kernel in [
                    Ref32,
                    Ref64,
                    Kara,
                    Scan,
                    Shuffle,
                    Window(1),
                    Window(2),
                    Window(4),
                    Window(8),
                    Window(16),
                ] {
                    let map = gpu.prepare(kernel, r).unwrap();
                    for outputs in [1, 4] {
                        let out = gpu
                            .fold_prepared_public(&batch, &map, 1, outputs, 1)
                            .unwrap()
                            .unwrap();
                        assert_eq!(
                            gpu.read(&out).unwrap()[0].evaluations(),
                            folds,
                            "{kernel:?}"
                        );
                        gpu.release(out).unwrap();
                    }
                }
                assert_eq!(gpu.read(&batch).unwrap(), source);
                gpu.release(batch).unwrap();
            } else {
                let tables: Vec<_> = inputs
                    .chunks_exact(4)
                    .map(|pair| Table::from_evaluations(pair.to_vec()).unwrap())
                    .collect();
                for early in [false, true] {
                    let batch = gpu.pack(&tables).unwrap();
                    let config = Evaluation {
                        early,
                        ..Default::default()
                    };
                    let stages = gpu.stages(batch, &[y, r], config).unwrap();
                    assert_eq!(stages.last().unwrap(), &folds);
                }
            }
        }
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn prepared_ownership_geometry_and_recovery() {
    let mut gpu = MetalContext::new().unwrap();
    let other = MetalContext::new().unwrap();
    let r = Quadratic128::new(
        Binary64::from_bits(3).unwrap(),
        Binary64::from_bits(1 << 63).unwrap(),
    );
    let source = [Table::from_evaluations(vec![Binary64::ZERO, Binary64::ONE]).unwrap()];
    let batch = gpu.pack(&source).unwrap();
    let kernel = Kernel::Window(4);
    let foreign = other.prepare(kernel, r).unwrap();
    assert!(matches!(
        gpu.fold_prepared_public(&batch, &foreign, 1, 1, 1),
        Err(Error::Context)
    ));
    let map = gpu.prepare(kernel, r).unwrap();
    for (widths, outputs, reps) in [(0, 1, 1), (1, 0, 1), (1, 3, 1), (1, 1, 0), (1, 1, 257)] {
        assert!(matches!(
            gpu.fold_prepared_public(&batch, &map, widths, outputs, reps),
            Err(Error::Shape)
        ));
    }
    let (width, limit) = gpu.limits(kernel).unwrap();
    for widths in [limit / width + 1, usize::MAX] {
        assert!(matches!(
            gpu.fold_prepared_public(&batch, &map, widths, 1, 1),
            Err(Error::Limit)
        ));
    }
    for (count, len) in [(0, 1), (1, 0), (1, 3)] {
        assert!(matches!(
            gpu.populate(count, len, |_, _| unreachable!()),
            Err(Error::Shape)
        ));
    }
    let (_, max_bytes, _) = gpu.device_info();
    assert!(matches!(
        gpu.populate(max_bytes / 8 + 1, 1, |_, _| unreachable!()),
        Err(Error::Limit)
    ));
    assert_eq!(gpu.equality(&[r; 32]), Err(Error::Limit));
    for config in [
        Evaluation {
            layout: Layout::Strided,
            ..Default::default()
        },
        Evaluation {
            remaining: 1,
            ..Default::default()
        },
        Evaluation {
            early: true,
            ..Default::default()
        },
        Evaluation {
            tail: 1,
            ..Default::default()
        },
    ] {
        assert_eq!(gpu.trial(&batch, &[r], config), Err(Error::Shape));
    }

    // Neither rejected calls nor cache eviction invalidate outstanding handles.
    for reps in [1, 256, 1] {
        gpu.clear();
        let out = gpu
            .fold_prepared_public(&batch, &map, 1, 4, reps)
            .unwrap()
            .unwrap();
        let mut expected = r;
        for _ in 1..reps {
            let (a, b) = expected.into_components();
            expected = r.mul_base(a + b).add_base(a);
        }
        assert_eq!(gpu.read(&out).unwrap()[0].evaluations(), &[expected]);
        gpu.release(out).unwrap();
        assert_eq!(gpu.retained_bytes(), 16);
    }
    assert_eq!(gpu.read(&batch).unwrap(), source);
}
