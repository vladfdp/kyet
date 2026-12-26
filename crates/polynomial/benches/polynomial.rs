mod additive;
#[path = "../../../benches/common/mod.rs"]
mod common;

use std::{array, hint::black_box};

use ark_ff::{Fp64, MontBackend, MontConfig};
use ark_poly::{DenseMultilinearExtension, Polynomial};
use criterion::{BatchSize, BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use kyet_field::{Binary64, ExtensionField, F2, Field, Quadratic128, Tower2};
use kyet_polynomial::{
    MultilinearCoefficientPolynomial, MultilinearEvaluationPolynomial, MultilinearPoly,
    UnivariateCoefficientPolynomial, UnivariatePoly, equality_hypercube, evaluate_equality,
};

use common::{Inputs, SEED, binary64, binary128, quadratic128, tower64, tower128};

const SIZES: [usize; 3] = [8, 12, 16];
const COLUMNS: usize = 4;

#[derive(MontConfig)]
#[modulus = "18446744069414584321"]
#[generator = "7"]
pub struct GoldilocksConfig;
type Goldilocks = Fp64<MontBackend<GoldilocksConfig, 1>>;

fn bit(inputs: &mut Inputs) -> F2 {
    F2::from(inputs.word() & 1 != 0)
}

fn mle<F: Field>(
    inputs: &mut Inputs,
    n_vars: usize,
    sample: fn(&mut Inputs) -> F,
) -> MultilinearEvaluationPolynomial<F> {
    MultilinearEvaluationPolynomial::from_evaluations(inputs.table(1 << n_vars, sample)).unwrap()
}

fn same_field_mle<F: Field>(c: &mut Criterion, name: &str, sample: fn(&mut Inputs) -> F) {
    let mut group = common::flat_group(c, format!("mle/{name}"));
    for n_vars in SIZES {
        let mut inputs = Inputs::new(SEED);
        let table = mle(&mut inputs, n_vars, sample);
        let point = inputs.table(n_vars, sample);
        let challenge = point[0];
        let n = 1 << n_vars;

        group.throughput(Throughput::Elements(n / 2));
        group.bench_function(BenchmarkId::new("fold_borrowed", n_vars), |b| {
            b.iter(|| black_box(&table).fold(black_box(challenge)).unwrap());
        });
        group.bench_function(BenchmarkId::new("fold_in_place", n_vars), |b| {
            b.iter_batched_ref(
                || table.clone(),
                |table| {
                    black_box(table)
                        .fold_in_place(black_box(challenge))
                        .unwrap()
                },
                BatchSize::PerIteration,
            );
        });

        group.throughput(Throughput::Elements(n));
        group.bench_function(BenchmarkId::new("clone_table", n_vars), |b| {
            b.iter(|| black_box(&table).clone());
        });
        group.bench_function(BenchmarkId::new("evaluate", n_vars), |b| {
            b.iter(|| black_box(&table).evaluate(black_box(&point)).unwrap());
        });
    }
}

fn mixed_mle<B: Field, E: ExtensionField<B>>(
    c: &mut Criterion,
    name: &str,
    base: fn(&mut Inputs) -> B,
    extension: fn(&mut Inputs) -> E,
) {
    let mut group = common::flat_group(c, format!("mle/{name}"));
    for n_vars in SIZES {
        let mut inputs = Inputs::new(SEED);
        let table = mle(&mut inputs, n_vars, base);
        let point = inputs.table(n_vars, extension);
        let n = 1 << n_vars;

        group.throughput(Throughput::Elements(n / 2));
        group.bench_function(BenchmarkId::new("fold_ext", n_vars), |b| {
            b.iter(|| black_box(&table).fold_ext(black_box(point[0])).unwrap());
        });

        group.throughput(Throughput::Elements(n));
        group.bench_function(BenchmarkId::new("evaluate_ext", n_vars), |b| {
            b.iter(|| black_box(&table).evaluate_ext(black_box(&point)).unwrap());
        });
    }
}

fn equality_and_basis(c: &mut Criterion) {
    let mut equality = common::flat_group(c, "mle/equality-quadratic128");
    for n_vars in SIZES {
        let mut inputs = Inputs::new(SEED);
        let point = inputs.table(n_vars, quadratic128);
        let other = inputs.table(n_vars, quadratic128);
        equality.throughput(Throughput::Elements(n_vars as u64));
        equality.bench_function(BenchmarkId::new("at_point", n_vars), |b| {
            b.iter(|| evaluate_equality(black_box(&point), black_box(&other)).unwrap());
        });
        equality.throughput(Throughput::Elements(1 << n_vars));
        equality.bench_function(BenchmarkId::new("hypercube", n_vars), |b| {
            b.iter(|| equality_hypercube(black_box(&point)).unwrap());
        });
    }
    equality.finish();

    let mut basis = common::flat_group(c, "mle/basis-binary64");
    for n_vars in SIZES {
        let mut inputs = Inputs::new(SEED);
        let coefficients = MultilinearCoefficientPolynomial::from_coefficients(
            inputs.table(1 << n_vars, binary64),
        )
        .unwrap();
        assert_eq!(
            coefficients.clone().into_evaluations().into_coefficients(),
            coefficients
        );

        basis.throughput(Throughput::Elements(1 << n_vars));
        basis.bench_function(BenchmarkId::new("to_evaluations", n_vars), |b| {
            b.iter_batched(
                || coefficients.clone(),
                |poly| black_box(poly).into_evaluations(),
                BatchSize::PerIteration,
            );
        });

        let evaluations = coefficients.into_evaluations();
        basis.bench_function(BenchmarkId::new("to_coefficients", n_vars), |b| {
            b.iter_batched(
                || evaluations.clone(),
                |poly| black_box(poly).into_coefficients(),
                BatchSize::PerIteration,
            );
        });
    }
}

fn horner(c: &mut Criterion) {
    let mut group = common::flat_group(c, "univariate/horner");
    for count in [16, 256, 4096] {
        let mut inputs = Inputs::new(SEED);
        let coefficients =
            UnivariateCoefficientPolynomial::from_coefficients(inputs.table(count, binary64));
        assert_eq!(coefficients.coefficients().len(), count);
        let base_point = binary64(&mut inputs);
        let ext_point = quadratic128(&mut inputs);
        group.throughput(Throughput::Elements(count as u64));
        group.bench_function(BenchmarkId::new("binary64", count), |b| {
            b.iter(|| black_box(&coefficients).evaluate(black_box(base_point)));
        });
        group.bench_function(BenchmarkId::new("binary64-quadratic128", count), |b| {
            b.iter(|| black_box(&coefficients).evaluate_ext(black_box(ext_point)));
        });
    }
}

fn univariate_arithmetic(c: &mut Criterion) {
    let mut group = common::flat_group(c, "arithmetic/univariate-binary64");
    for n in [16, 256] {
        let mut inputs = Inputs::new(SEED);
        let mut polynomial = |len| {
            let p = UnivariateCoefficientPolynomial::from_coefficients(inputs.table(len, binary64));
            assert_eq!(p.coefficients().len(), len);
            p
        };
        let a = polynomial(n);
        group.throughput(Throughput::Elements(n as u64));
        let b = polynomial(n);
        group.bench_function(BenchmarkId::new("mul", n), |bench| {
            bench.iter(|| black_box(&a) * black_box(&b));
        });
        drop(b);

        let divisor = polynomial(n / 2);
        {
            let (q, rem) = a.div_rem(&divisor).unwrap();
            assert_eq!(&(&q * &divisor) + &rem, a);
        }
        group.bench_function(BenchmarkId::new("div_rem", n), |bench| {
            bench.iter(|| black_box(&a).div_rem(black_box(&divisor)).unwrap());
        });
        drop(divisor);

        let r = binary64(&mut inputs);
        assert_eq!(a.div_by_linear(r).1, a.evaluate(r));
        group.bench_function(BenchmarkId::new("div_by_linear", n), |bench| {
            bench.iter(|| black_box(&a).div_by_linear(black_box(r)));
        });
    }
}

fn multilinear_arithmetic(c: &mut Criterion) {
    let mut group = common::flat_group(c, "arithmetic/mle-binary64");
    for n_vars in [12, 16] {
        let mut inputs = Inputs::new(SEED);
        let tables: [BaseMle; COLUMNS] = array::from_fn(|_| mle(&mut inputs, n_vars, binary64));
        let terms = tables
            .each_ref()
            .map(|table| (binary64(&mut inputs), table));
        {
            let sum = BaseMle::linear_combination(&terms).unwrap();
            let product = tables[0].pointwise_mul(&tables[1]).unwrap();
            for i in 0..1 << n_vars {
                let expected = terms.iter().fold(Binary64::ZERO, |acc, &(weight, table)| {
                    acc + weight * table.evaluations()[i]
                });
                assert_eq!(sum.evaluations()[i], expected);
                assert_eq!(
                    product.evaluations()[i],
                    tables[0].evaluations()[i] * tables[1].evaluations()[i]
                );
            }
        }

        group.throughput(Throughput::Elements(1 << n_vars));
        group.bench_function(BenchmarkId::new("pointwise_mul", n_vars), |bench| {
            bench.iter(|| {
                black_box(&tables[0])
                    .pointwise_mul(black_box(&tables[1]))
                    .unwrap()
            });
        });
        group.bench_function(BenchmarkId::new("linear_combination", n_vars), |bench| {
            bench.iter(|| BaseMle::linear_combination(black_box(&terms)).unwrap());
        });
    }
}

fn compare_arkworks(c: &mut Criterion) {
    let mut group = common::flat_group(c, "workload/mle_evaluate");
    for n_vars in SIZES {
        let mut inputs = Inputs::new(SEED);
        let words = inputs.table(1 << n_vars, Inputs::word);
        let coordinates = inputs.table(n_vars, Inputs::word);
        let kyet_table = MultilinearEvaluationPolynomial::from_evaluations(
            words
                .iter()
                .map(|&word| Binary64::from_bits(word).unwrap())
                .collect(),
        )
        .unwrap();
        let ark_table = DenseMultilinearExtension::from_evaluations_vec(
            n_vars,
            words.iter().copied().map(Goldilocks::from).collect(),
        );
        let kyet_point: Vec<_> = coordinates
            .iter()
            .map(|&x| Binary64::from_bits(x).unwrap())
            .collect();
        let ark_point: Vec<_> = coordinates.iter().copied().map(Goldilocks::from).collect();

        // A nontrivial cube vertex checks that both implementations use the
        // same coordinate and table ordering, independently of field arithmetic.
        let index = 1 | (1 << (n_vars - 2));
        let vertex = (0..n_vars).map(|i| u64::from(index & (1 << i) != 0));
        let kyet_vertex: Vec<_> = vertex
            .clone()
            .map(|x| Binary64::from_bits(x).unwrap())
            .collect();
        let ark_vertex: Vec<_> = vertex.map(Goldilocks::from).collect();
        assert_eq!(
            kyet_table.evaluate(&kyet_vertex).unwrap().to_bits(),
            words[index]
        );
        assert_eq!(
            ark_table.evaluate(&ark_vertex),
            Goldilocks::from(words[index])
        );

        group.throughput(Throughput::Elements(1 << n_vars));
        group.bench_function(BenchmarkId::new("kyet-binary64", n_vars), |b| {
            b.iter(|| {
                black_box(&kyet_table)
                    .evaluate(black_box(&kyet_point))
                    .unwrap()
            });
        });
        group.bench_function(BenchmarkId::new("arkworks-goldilocks", n_vars), |b| {
            b.iter(|| black_box(&ark_table).evaluate(black_box(&ark_point)));
        });
    }
}

fn dot<B: Field, E: ExtensionField<B>>(values: &[B], weights: &[E]) -> E {
    values
        .iter()
        .zip(weights)
        .fold(E::ZERO, |sum, (&value, &weight)| {
            sum + weight.mul_base(value)
        })
}

fn evaluate_by_folding<B: Field, E: ExtensionField<B>>(
    tables: &[MultilinearEvaluationPolynomial<B>; COLUMNS],
    point: &[E],
) -> [E; COLUMNS] {
    array::from_fn(|i| tables[i].evaluate_ext(point).unwrap())
}

fn evaluate_by_weights<B: Field, E: ExtensionField<B>>(
    tables: &[MultilinearEvaluationPolynomial<B>; COLUMNS],
    point: &[E],
) -> [E; COLUMNS] {
    let weights = equality_hypercube(point).unwrap();
    array::from_fn(|i| dot(tables[i].evaluations(), &weights))
}

fn shared_point(c: &mut Criterion) {
    let mut group = common::flat_group(c, "workload/mle_shared_point_binary64-quadratic128");
    for n_vars in SIZES {
        let mut inputs = Inputs::new(SEED);
        let tables = array::from_fn(|_| mle(&mut inputs, n_vars, binary64));
        let point = inputs.table(n_vars, quadratic128);
        assert_eq!(
            evaluate_by_folding(&tables, &point),
            evaluate_by_weights(&tables, &point),
        );
        group.throughput(Throughput::Elements((COLUMNS << n_vars) as u64));
        group.bench_function(BenchmarkId::new("fold_each", n_vars), |b| {
            b.iter(|| evaluate_by_folding(black_box(&tables), black_box(&point)));
        });
        group.bench_function(BenchmarkId::new("build_eq_then_dot", n_vars), |b| {
            b.iter(|| evaluate_by_weights(black_box(&tables), black_box(&point)));
        });
    }
}

type BaseMle = MultilinearEvaluationPolynomial<Binary64>;

fn product_sumcheck_round(
    left: &BaseMle,
    right: &BaseMle,
    challenge: Quadratic128,
) -> (
    Quadratic128,
    [MultilinearEvaluationPolynomial<Quadratic128>; 2],
) {
    let mut at_zero = Binary64::ZERO;
    let mut at_one = Binary64::ZERO;
    let mut quadratic = Binary64::ZERO;
    let (left_pairs, _) = left.evaluations().as_chunks::<2>();
    let (right_pairs, _) = right.evaluations().as_chunks::<2>();
    for (&[a0, a1], &[b0, b1]) in left_pairs.iter().zip(right_pairs) {
        at_zero += a0 * b0;
        at_one += a1 * b1;
        quadratic += (a1 - a0) * (b1 - b0);
    }
    let linear = at_one - at_zero - quadratic;
    let claim = (challenge.mul_base(quadratic).add_base(linear) * challenge).add_base(at_zero);
    let bound = [
        left.fold_ext(challenge).unwrap(),
        right.fold_ext(challenge).unwrap(),
    ];
    (claim, bound)
}

fn sumcheck(c: &mut Criterion) {
    let mut group = common::flat_group(c, "workload/product_sumcheck_round_binary64-quadratic128");
    for n_vars in SIZES {
        let mut inputs = Inputs::new(SEED);
        let left = mle(&mut inputs, n_vars, binary64);
        let right = mle(&mut inputs, n_vars, binary64);
        let challenge = quadratic128(&mut inputs);
        {
            let (claim, [bound_left, bound_right]) =
                product_sumcheck_round(&left, &right, challenge);
            let expected = bound_left
                .evaluations()
                .iter()
                .zip(bound_right.evaluations())
                .fold(Quadratic128::ZERO, |sum, (&a, &b)| sum + a * b);
            assert_eq!(claim, expected);
        }

        group.throughput(Throughput::Elements(2 << n_vars));
        group.bench_function(BenchmarkId::from_parameter(n_vars), |b| {
            b.iter(|| {
                product_sumcheck_round(black_box(&left), black_box(&right), black_box(challenge))
            });
        });
    }
}

fn benchmarks(c: &mut Criterion) {
    same_field_mle(c, "binary64", binary64);
    same_field_mle(c, "binary128", binary128);
    same_field_mle(c, "quadratic128", quadratic128);
    same_field_mle(c, "tower128", tower128);
    mixed_mle(c, "binary64-quadratic128", binary64, quadratic128);
    mixed_mle(c, "tower64-tower128", tower64, tower128);
    mixed_mle(c, "f2-tower2", bit, |rng| Tower2::new(bit(rng), bit(rng)));
    equality_and_basis(c);
    horner(c);
    univariate_arithmetic(c);
    multilinear_arithmetic(c);
    compare_arkworks(c);
    shared_point(c);
    sumcheck(c);
    additive::benchmarks(c);
}

criterion_group! {
    name = polynomial;
    config = common::criterion();
    targets = benchmarks
}
criterion_main!(polynomial);
