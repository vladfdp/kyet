//! Independent checks of a repeated input even when its gate IDs differ.

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{Circuit, Direct, Gate::*, Prover, Table, direct_claim};

#[test]
fn square_lines_have_only_even_coefficients() {
    let y = Q::new(B::ZERO, B::ONE);
    let point = [y, Q::ONE, Q::ZERO, y + Q::ONE, y];
    let c = Circuit::new(1, vec![Input(0), Input(0), Mul(0, 1)], 2).unwrap();
    let b = |v| B::from_bits(v).unwrap();
    for n in 0..=point.len() {
        let v = 0..1u64 << n;
        let bit = Mle::from_evaluations(v.clone().map(|i| F2::from(i % 3 == 1)).collect()).unwrap();
        let base = Mle::from_evaluations(v.clone().map(|i| b(i * i + 9)).collect()).unwrap();
        let wide =
            Mle::from_evaluations(v.map(|i| Q::new(b(i + 11), b(3 * i * i))).collect()).unwrap();
        for t in [
            Table::Bit(&bit),
            Table::Base(&base),
            Table::Extension(&wide),
        ] {
            let tables = [t];
            let mut rows: Vec<_> = (0..1 << n).map(|i| t.value(i)).collect();
            let sum = rows.iter().fold(Q::ZERO, |s, &x| s + x * x);
            assert_eq!(direct_claim(&c, n, &tables), Ok(sum));
            let (actual, prepared) = Prover::prepare(&c, n, &tables).unwrap();
            assert_eq!(actual, sum);
            let mut provers = vec![prepared, Prover::with_claim(&c, n, &tables, sum).unwrap()];
            for mode in [Direct::Scalar, Direct::Deferred, Direct::Simd] {
                let p = Prover::direct(&c, n, &tables, None, mode).unwrap();
                #[cfg(feature = "parallel")]
                let p = p.with_direct_workers(3, 1).unwrap();
                provers.push(p);
            }
            for &r in &point[..n] {
                let mut expected = [Q::ZERO; 3];
                rows = rows
                    .chunks_exact(2)
                    .map(|pair| {
                        let d = pair[1] + pair[0];
                        expected[0] += pair[0] * pair[0];
                        expected[2] += d * d;
                        pair[0] + r * d
                    })
                    .collect();
                for p in &mut provers {
                    let g = p.round_polynomial().unwrap();
                    assert!(g.coefficients().len() <= 3);
                    let mut padded = [Q::ZERO; 3];
                    padded[..g.coefficients().len()].copy_from_slice(g.coefficients());
                    assert_eq!(padded, expected);
                    p.bind(r).unwrap();
                }
            }
            for p in provers {
                assert_eq!(p.finish().unwrap(), rows);
            }
        }
    }
}
