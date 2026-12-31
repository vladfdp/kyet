use crate::common::{self, Inputs, SEED, binary64, binary128, quadratic128};
use criterion::{BatchSize, BenchmarkId, Criterion, Throughput};
use kyet_field::{Binary64, Binary128, BinaryField, Field};
use kyet_polynomial::{AdditiveNtt, UnivariateCoefficientPolynomial as Poly, UnivariatePoly};
use std::hint::black_box;

fn transforms<F: BinaryField>(
    c: &mut Criterion,
    name: &str,
    sample: fn(&mut Inputs) -> F,
    make: impl Fn(usize, F) -> AdditiveNtt<F>,
) {
    let mut group = common::flat_group(c, format!("ntt/{name}"));
    for m in [8, 12, 16, 20] {
        let mut rng = Inputs::new(SEED);
        let shift = sample(&mut rng);
        let plan = make(m, shift);
        let n = plan.size();
        let data = rng.table(n, sample);
        let mut evals = data.clone();
        plan.forward(&mut evals).unwrap();
        let mut check = evals.clone();
        plan.inverse(&mut check).unwrap();
        assert_eq!(check, data);
        group.throughput(Throughput::Elements(n as u64));

        for (op, source, transform) in [
            (
                "forward",
                &data,
                AdditiveNtt::<F>::forward
                    as fn(
                        &AdditiveNtt<F>,
                        &mut [F],
                    ) -> Result<(), kyet_polynomial::AdditiveNttError>,
            ),
            ("inverse", &evals, AdditiveNtt::<F>::inverse),
        ] {
            group.bench_function(BenchmarkId::new(op, m), |b| {
                b.iter_batched_ref(
                    || source.clone(),
                    |table| transform(black_box(&plan), black_box(table)).unwrap(),
                    BatchSize::PerIteration,
                );
            });
        }
    }
}

fn workflows(c: &mut Criterion) {
    let mut group = common::flat_group(c, "ntt/workflow");
    for m in [8, 12, 16] {
        let n = 1 << m;
        let mut rng = Inputs::new(SEED);
        let shift = binary64(&mut rng);
        let plan = AdditiveNtt::<Binary64>::cantor(m, shift).unwrap();
        let data = rng.table(n, binary64);
        let poly = Poly::from_coefficients(data.clone());
        let points: Vec<_> = (0..n).map(|i| plan.point(i).unwrap()).collect();
        let evals = plan.evaluate(&poly).unwrap();
        for j in [0, 1, n / 2, n - 1] {
            assert_eq!(evals[j], poly.evaluate(points[j]));
        }
        let mixed = rng.table(n, quadratic128);
        let batch = rng.table(n * 8, binary64);
        let input = &data[..n / 4];
        let mut output = vec![Binary64::ZERO; n];
        plan.extend(input, &mut output).unwrap();
        assert_eq!(&output[..n / 4], input);
        group.throughput(Throughput::Elements(m as u64));
        group.bench_function(BenchmarkId::new("construct", m), |b| {
            b.iter(|| AdditiveNtt::<Binary64>::cantor(black_box(m), black_box(shift)).unwrap());
        });
        group.throughput(Throughput::Elements(n as u64));
        if m <= 12 {
            group.bench_function(BenchmarkId::new("horner", m), |b| {
                b.iter(|| {
                    let p = black_box(&poly);
                    black_box(&points)
                        .iter()
                        .map(|&x| p.evaluate(x))
                        .collect::<Vec<_>>()
                });
            });
        }
        group.bench_function(BenchmarkId::new("evaluate", m), |b| {
            b.iter(|| black_box(&plan).evaluate(black_box(&poly)).unwrap());
        });
        group.bench_function(BenchmarkId::new("interpolate", m), |b| {
            b.iter_batched(
                || evals.clone(),
                |v| black_box(&plan).interpolate(black_box(v)).unwrap(),
                BatchSize::PerIteration,
            );
        });
        group.bench_function(BenchmarkId::new("convert", m), |b| {
            b.iter_batched_ref(
                || data.clone(),
                |v| black_box(&plan).monomial_to_novel(black_box(v)).unwrap(),
                BatchSize::PerIteration,
            );
        });
        group.bench_function(BenchmarkId::new("mixed", m), |b| {
            b.iter_batched_ref(
                || mixed.clone(),
                |v| black_box(&plan).forward_ext(black_box(v)).unwrap(),
                BatchSize::PerIteration,
            );
        });
        group.bench_function(BenchmarkId::new("extend4", m), |b| {
            b.iter(|| {
                black_box(&plan)
                    .extend(black_box(input), black_box(&mut output))
                    .unwrap()
            });
        });
        group.bench_function(BenchmarkId::new("padded4", m), |b| {
            b.iter(|| {
                black_box(&plan)
                    .forward_padded(black_box(input), black_box(&mut output))
                    .unwrap()
            });
        });
        group.throughput(Throughput::Elements((n * 8) as u64));
        group.bench_function(BenchmarkId::new("batch8", m), |b| {
            b.iter_batched_ref(
                || batch.clone(),
                |v| black_box(&plan).forward_batch(black_box(v), 8).unwrap(),
                BatchSize::PerIteration,
            );
        });
    }
}

pub(super) fn benchmarks(c: &mut Criterion) {
    transforms(c, "binary64", binary64, |m, s| {
        AdditiveNtt::<Binary64>::cantor(m, s).unwrap()
    });
    transforms(c, "binary128", binary128, |m, s| {
        AdditiveNtt::<Binary128>::cantor(m, s).unwrap()
    });
    transforms(c, "quadratic128", quadratic128, |m, s| {
        let basis = (0..m)
            .map(|i| {
                kyet_field::Quadratic128::new(Binary64::from_bits(1 << i).unwrap(), Binary64::ZERO)
            })
            .collect::<Vec<_>>();
        AdditiveNtt::new(&basis, s).unwrap()
    });
    workflows(c);
}
