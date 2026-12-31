//! Check outer products against full convolution and literal cube sums.

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{Circuit, Direct, Gate::*, Prover, Table, direct_claim};

const Y: Q = Q::new(B::ZERO, B::ONE);

fn check(c: &Circuit<Q>, t: &[Table<'_>], point: &[Q], sum: Q) {
    let n = point.len();
    assert_eq!(direct_claim(c, n, t), Ok(sum));
    let mut reference = Prover::reference(c, n, t).unwrap();
    let (actual, prepared) = Prover::prepare(c, n, t).unwrap();
    assert_eq!(actual, sum);
    let mut provers = vec![prepared, Prover::with_claim(c, n, t, sum).unwrap()];
    for mode in [Direct::Scalar, Direct::Deferred, Direct::Simd] {
        let (actual, p) = Prover::prepare_direct(c, n, t, mode).unwrap();
        assert_eq!(actual, sum);
        provers.push(p);
        for hint in [None, Some(sum)] {
            let p = Prover::direct(c, n, t, hint, mode).unwrap();
            #[cfg(feature = "parallel")]
            let p = p.with_direct_workers(3, 1).unwrap();
            provers.push(p);
        }
    }
    for &r in point {
        let g = reference.round_polynomial().unwrap();
        for p in &mut provers {
            assert_eq!(p.round_polynomial().unwrap(), g);
            p.bind(r).unwrap();
        }
        reference.bind(r).unwrap();
    }
    let inputs = reference.finish().unwrap();
    for p in provers {
        assert_eq!(p.finish().unwrap(), inputs);
    }
}

#[test]
fn nested_offsets_and_scales_in_both_orders() {
    let point = [Y, Q::ZERO, Q::ONE, Y + Q::ONE, Y.square(), Y, Y, Q::ONE];
    for n in [0, 1, 2, 4, 8] {
        let len = 1 << n;
        let b = |v: usize| B::from_bits(v as u64).unwrap();
        let bit = Mle::from_evaluations((0..len).map(|i| F2::from(i % 3 == 0)).collect()).unwrap();
        let base = Mle::from_evaluations((0..len).map(|i| b(i * i + 1)).collect()).unwrap();
        let wide =
            Mle::from_evaluations((0..len).map(|i| Q::new(b(i + 7), b(11 * i))).collect()).unwrap();
        let t = [
            Table::Bit(&bit),
            Table::Base(&base),
            Table::Extension(&wide),
            Table::Base(&base),
        ];
        for scale in [Q::ZERO, Y + Q::ONE] {
            for (p, product) in [(Mul(1, 1), 2), (Mul(1, 3), 2), (Mul(0, 4), 3)] {
                // A zero scale must leave only the outer offset. Unused
                // gates stay in the circuit and every original table folds.
                let c = Circuit::new(
                    4,
                    vec![
                        Input(0),
                        Input(1),
                        Input(2),
                        Input(3),
                        Mul(2, 1),
                        p,
                        Constant(Y),
                        Add(6, 5),
                        Constant(scale),
                        Mul(7, 8),
                        Constant(Q::ONE),
                        Add(9, 10),
                        Mul(6, 11),
                        Mul(0, 12),
                    ],
                    12,
                )
                .unwrap();
                let sum = (0..len).fold(Q::ZERO, |s, i| {
                    let x = t[1].value(i);
                    let term = if product == 2 {
                        x * x
                    } else {
                        t[0].value(i) * t[2].value(i) * x
                    };
                    s + Y * ((Y + term) * scale + Q::ONE)
                });
                check(&c, &t, &point[..n], sum);
            }
        }
    }
}

#[test]
fn offset_inside_a_factor_is_never_an_outer_offset() {
    let a = Mle::from_evaluations(vec![Q::ZERO, Y, Q::ONE, Y]).unwrap();
    let b = Mle::from_evaluations(vec![Q::ONE, Y, Y, Q::ZERO]).unwrap();
    let c = Circuit::new(
        2,
        vec![Input(0), Input(1), Constant(Y), Add(2, 0), Mul(3, 1)],
        4,
    )
    .unwrap();
    let t = [Table::Extension(&a), Table::Extension(&b)];
    let sum = (0..4).fold(Q::ZERO, |s, i| s + (Y + t[0].value(i)) * t[1].value(i));
    check(&c, &t, &[Y, Y + Q::ONE], sum);
}
