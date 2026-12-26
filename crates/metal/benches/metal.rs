//! Warm, synchronous timings on identical tables. Device setup and oracle
//! checks run outside Criterion's loop, including during a correctness dry run.

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[allow(dead_code)]
#[path = "../../../benches/common/mod.rs"]
mod common;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod native {
    use super::common::{self, Inputs, binary64, quadratic128};
    use criterion::{Criterion, Throughput};
    use kyet_field::{Binary64, Quadratic128};
    use kyet_metal::MetalContext;
    use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};
    use std::hint::black_box;

    fn fold(tables: &[Table<Binary64>], r: Quadratic128) -> Vec<Table<Quadratic128>> {
        tables.iter().map(|t| t.fold_ext(r).unwrap()).collect()
    }

    fn evaluate(tables: &[Table<Binary64>], point: &[Quadratic128]) -> Vec<Quadratic128> {
        tables
            .iter()
            .map(|t| t.evaluate_ext(point).unwrap())
            .collect()
    }

    pub(super) fn benchmarks(c: &mut Criterion) {
        let mut inputs = Inputs::new(42);
        let tables: Vec<_> = (0..2)
            .map(|_| Table::from_evaluations(inputs.table(1 << 16, binary64)).unwrap())
            .collect();
        let point = inputs.table(16, quadratic128);
        let r = point[0];
        let mut gpu = MetalContext::new().expect("a working Metal device is required");
        {
            let batch = gpu.pack(&tables).unwrap();
            let output = gpu.fold_ext(&batch, r).unwrap().unwrap();
            assert_eq!(gpu.read(&output).unwrap(), fold(&tables, r));
            assert_eq!(
                gpu.evaluate_ext(&batch, &point).unwrap(),
                evaluate(&tables, &point)
            );
        }

        let mut group = common::flat_group(c, "metal/fold/b2-n16");
        group.throughput(Throughput::Elements(1 << 16));
        group.bench_function("cpu", |b| {
            b.iter(|| fold(black_box(&tables), black_box(r)));
        });
        group.bench_function("end_to_end", |b| {
            b.iter(|| {
                let batch = gpu.pack(black_box(&tables)).unwrap();
                let output = gpu.fold_ext(&batch, black_box(r)).unwrap().unwrap();
                gpu.read(&output).unwrap()
            });
        });
        {
            let batch = gpu.pack(&tables).unwrap();
            group.bench_function("resident", |b| {
                b.iter(|| {
                    gpu.fold_ext(black_box(&batch), black_box(r))
                        .unwrap()
                        .unwrap()
                });
            });
        }
        group.finish();

        let mut group = common::flat_group(c, "metal/evaluate/b2-n16");
        group.throughput(Throughput::Elements(2 << 16));
        group.bench_function("cpu", |b| {
            b.iter(|| evaluate(black_box(&tables), black_box(&point)));
        });
        group.bench_function("end_to_end", |b| {
            b.iter(|| {
                let batch = gpu.pack(black_box(&tables)).unwrap();
                gpu.evaluate_ext(&batch, black_box(&point)).unwrap()
            });
        });
        let batch = gpu.pack(&tables).unwrap();
        group.bench_function("resident", |b| {
            b.iter(|| {
                gpu.evaluate_ext(black_box(&batch), black_box(&point))
                    .unwrap()
            });
        });
        group.finish();
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
criterion::criterion_group! {
    name = metal;
    config = common::criterion();
    targets = native::benchmarks
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
criterion::criterion_main!(metal);

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn main() {
    eprintln!("Skipped Metal benchmarks. Native Apple Silicon macOS is required.");
}
