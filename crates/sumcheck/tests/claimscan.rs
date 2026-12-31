//! Direct claim scans agree with original-vertex evaluation and preserve ordinary powers.

mod oracle;

use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{
    Circuit, Error, Gate::*, Prover, Table, Verifier, direct_claim, initial_claim,
};
use oracle::{base, indexed, q, remaining, values};

const O: Q = Q::ONE;
const Z: Q = Q::ZERO;

#[test]
fn every_field_order_association_repeat_and_fallback() {
    let y = q(0, 1);
    let gates = vec![
        Input(0),
        Input(1),
        Input(2),
        Input(0),
        Mul(0, 1),
        Mul(2, 4),
        Mul(4, 2),
        Mul(0, 3),
        Mul(7, 3),
        Mul(7, 7),
        Constant(y),
        Add(6, 10),
        Mul(6, 10),
        Add(4, 4),
        Mul(0, 0),
        Mul(1, 2),
        Mul(0, 15),
    ];
    // One circuit includes unreachable products and a second gate for input 0.
    type Term<'a> = (Q, &'a [usize]);
    let cases: &[(usize, &[Term<'_>])] = &[
        (4, &[(O, &[0, 1])]),
        (5, &[(O, &[0, 1, 2])]),
        (6, &[(O, &[0, 1, 2])]),
        (7, &[(O, &[0, 0])]),
        (8, &[(O, &[0, 0, 0])]),
        (9, &[(O, &[0, 0, 0, 0])]),
        (11, &[(O, &[0, 1, 2]), (y, &[])]),
        (12, &[(y, &[0, 1, 2])]),
        (13, &[(O, &[0, 1]), (O, &[0, 1])]),
        (14, &[(O, &[0, 0])]),
        (16, &[(O, &[0, 1, 2])]),
    ];
    let mut state = 0x7bc2_36f5_1d65_e47bu64;
    let mut word = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        state
    };
    for n in [0, 1, 3, 5, 8] {
        let count = 1usize << n;
        let bits: [_; 3] = std::array::from_fn(|_| {
            Mle::from_evaluations((0..count).map(|_| F2::from(word() >> 63 != 0)).collect())
                .unwrap()
        });
        let narrow: [_; 3] = std::array::from_fn(|_| {
            Mle::from_evaluations((0..count).map(|_| base(word())).collect()).unwrap()
        });
        let wide: [_; 3] = std::array::from_fn(|_| {
            Mle::from_evaluations((0..count).map(|_| q(word(), word())).collect()).unwrap()
        });
        for &(output, terms) in cases {
            let c = Circuit::new(3, gates.clone(), output).unwrap();
            for layout in 0..27 {
                let tables: [_; 3] =
                    std::array::from_fn(|i| match layout / 3usize.pow(i as u32) % 3 {
                        0 => Table::Bit(&bits[i]),
                        1 => Table::Base(&narrow[i]),
                        _ => Table::Extension(&wide[i]),
                    });
                let sum = direct_claim(&c, n, &tables).unwrap();
                assert_eq!(sum, initial_claim(&c, n, &tables).unwrap());
                if n <= 3 {
                    assert_eq!(sum, remaining(&tables, n, &[], &|v| indexed(terms, v)));
                }
            }
        }
    }
}

#[test]
fn a_boolean_sum_preserves_the_ordinary_off_cube_product() {
    let y = q(0, 1);
    let b = Mle::from_evaluations(vec![base(0), base(1)]).unwrap();
    let bit = Mle::from_evaluations(vec![F2::ZERO, F2::ONE]).unwrap();
    let ext = Mle::from_evaluations(vec![Z, O]).unwrap();
    for columns in [
        [Table::Base(&b); 3],
        [Table::Extension(&ext); 3],
        [Table::Bit(&bit), Table::Base(&b), Table::Extension(&ext)],
    ] {
        for factors in [&[0usize, 0][..], &[0, 1, 2][..]] {
            let c = Circuit::from_products(3, &[(O, factors)]).unwrap();
            let sum = direct_claim(&c, 1, &columns).unwrap();
            assert_eq!(sum, O);
            let mut p = Prover::with_claim(&c, 1, &columns, sum).unwrap();
            let mut v = Verifier::new(&c, 1, sum).unwrap();
            let g = p.round_polynomial().unwrap();
            for r in [Z, O, y, O + y] {
                assert_eq!(g.evaluate(r), factors.iter().fold(O, |a, _| a * r));
            }
            // The pointwise product table is still [0,1], with MLE X.
            assert_ne!(g.evaluate(y), y);
            v.receive_round(g).unwrap();
            v.bind(y).unwrap();
            p.bind(y).unwrap();
            let independent = values(&columns, &[y]);
            assert_eq!(p.finish().unwrap(), independent);
            v.finish().unwrap().check(&c, &independent).unwrap();
        }
    }
}

#[test]
fn validate_unused_columns_and_zero_variables_before_dispatch() {
    let y = q(0, 1);
    let c = Circuit::from_products(3, &[(O, &[0, 1])]).unwrap();
    let a = Mle::from_evaluations(vec![base(u64::MAX), base(1 << 63)]).unwrap();
    let constant = Mle::from_evaluations(vec![base(1)]).unwrap();
    let mut t = [Table::Base(&a); 3];
    assert_eq!(direct_claim(&c, 1, &t[..2]), Err(Error::InputCount));
    assert_eq!(direct_claim(&c, usize::MAX, &t), Err(Error::ResourceLimit));
    assert_eq!(direct_claim(&c, 0, &t), Err(Error::Dimension));
    let expected = t[0].value(0).square() + t[0].value(1).square();
    assert_eq!(direct_claim(&c, 1, &t), Ok(expected));
    t[2] = Table::Base(&constant);
    assert_eq!(direct_claim(&c, 1, &t), Err(Error::Dimension));
    assert_eq!(direct_claim(&c, 0, &[Table::Base(&constant); 3]), Ok(O));
    let no_inputs = Circuit::new(0, vec![Constant(y)], 0).unwrap();
    assert_eq!(direct_claim(&no_inputs, 0, &[]), Ok(y));
    assert_eq!(direct_claim(&no_inputs, 1, &[]), Ok(Z));
    assert_eq!(
        direct_claim(&no_inputs, usize::BITS as usize - 1, &[]),
        Ok(Z)
    );
    assert_eq!(
        direct_claim(&no_inputs, usize::BITS as usize, &[]),
        Err(Error::ResourceLimit)
    );
}
