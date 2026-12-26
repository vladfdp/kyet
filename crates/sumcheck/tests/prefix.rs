//! One identity across grouped, typed, delayed and structured proving.

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, equality_hypercube};
use kyet_sumcheck::{
    Circuit, CompressedRound, Direct, EqualityMode, EqualityProver, PackedBits, PackedSelectors,
    Prover, RoundPolynomial, SelectorGroup, SelectorWeights, Source, StreamingProver, Table,
    Verifier,
};

#[test]
fn zero_equality_prefix_crosses_a_tile_without_discarding_original_openings() {
    // At 11 variables each selector has 256 packed bytes. The two copies of
    // x0*x9 cancel, leaving x1 * (x1 + x10) * eq(z,x) as an ordinary product.
    const N: usize = 11;
    let y = Q::new(B::ZERO, B::ONE);
    let mut z = [y; N];
    z[2] = Q::ZERO;
    z[4] = Q::ONE;
    let mut point = z;
    point[1] = y.square();
    point[8] += Q::ONE;
    point[9] = y.square() + Q::ONE;
    point[10] = y + Q::ONE;
    let rows = 0usize..1 << N;
    let duplicate = Mle::from_evaluations(
        rows.clone()
            .map(|i| F2::from(i & 1 != 0 && i & (1 << 9) != 0))
            .collect(),
    )
    .unwrap();
    let bit = Mle::from_evaluations(rows.clone().map(|i| F2::from(i & 2 != 0)).collect()).unwrap();
    let value = |i: usize| B::from_bits((((i >> 1) ^ (i >> 10)) & 1) as u64).unwrap();
    let a = Mle::from_evaluations(rows.clone().map(value).collect()).unwrap();
    let eq = Mle::from_evaluations(equality_hypercube(&z).unwrap()).unwrap();
    let d = PackedBits::pack(&duplicate);
    let b = PackedBits::pack(&bit);
    let packed = PackedSelectors::new(&[&d, &b, &d]).unwrap();
    let dense = SelectorGroup::new(&[&duplicate, &bit, &duplicate]).unwrap();
    assert_eq!(packed.sum(), &bit);
    assert_eq!(dense.sum(), &bit);
    let terms: [(Q, &[usize]); 3] = [
        (Q::ONE, &[0, 3, 4]),
        (Q::ONE, &[1, 3, 4]),
        (Q::ONE, &[2, 3, 4]),
    ];
    let original = Circuit::from_products(5, &terms).unwrap();
    let reduced = Circuit::from_products(3, &[(Q::ONE, &[1, 2, 0])]).unwrap();
    let t = [
        Table::Bit(packed.sum()),
        Table::Base(&a),
        Table::Extension(&eq),
    ];
    let sources = [
        Source::Packed(&d),
        Source::Packed(&b),
        Source::Packed(&d),
        Source::Dense(t[1]),
        Source::Dense(t[2]),
    ];
    // The ninth bind materializes four rows from blocks spanning two tiles.
    let mut delayed = StreamingProver::new(&original, N, &sources, 8).unwrap();
    let widen =
        |i: usize| Mle::from_evaluations(rows.clone().map(|j| t[i].value(j)).collect()).unwrap();
    let (bit_q, base_q) = (widen(0), widen(1));
    let sum = z[1] * (Q::ONE + z[10]);
    let (computed, prepared) = Prover::prepare(&reduced, N, &t).unwrap();
    assert_eq!(computed, sum);
    #[cfg(feature = "parallel")]
    let prepared = prepared.with_worker_cutoff(3, 64).unwrap();
    let mut grouped = [
        prepared,
        Prover::with_claim(&reduced, N, &t, sum).unwrap(),
        Prover::direct(&reduced, N, &t, None, Direct::Simd).unwrap(),
    ];
    let mut structured = [EqualityMode::Stream, EqualityMode::Split].map(|mode| {
        let (actual, p) = EqualityProver::prepare(&bit_q, &base_q, &z, mode).unwrap();
        assert_eq!(actual, sum);
        p
    });
    let mut verifier = Verifier::new(&original, N, sum).unwrap();
    let mut prefix = Q::ONE;
    for (i, &r) in point.iter().enumerate() {
        let c = Q::ONE + z[i];
        // The Boolean suffix uses x1² = x1 only before coordinate one.
        // At that coordinate the full cubic is X(X + z10)(X + c).
        let coefficients = match i {
            0 => vec![c * sum, sum],
            1 => vec![Q::ZERO, c * z[10], c + z[10], Q::ONE],
            2..=8 => {
                let v = point[1] * (point[1] + z[10]);
                vec![c * v, v]
            }
            _ => vec![],
        };
        assert_eq!(prefix.is_zero(), i > 8);
        let expected = RoundPolynomial::from_coefficients(
            coefficients.into_iter().map(|x| prefix * x).collect(),
        );
        let g = delayed.round_polynomial().unwrap();
        assert_eq!(g, expected);
        for p in &mut grouped {
            assert_eq!(p.round_polynomial().unwrap(), expected);
        }
        for p in &mut structured {
            assert_eq!(p.round_polynomial().unwrap(), expected);
        }
        verifier
            .receive_compressed(CompressedRound::encode(&g, 3).unwrap())
            .unwrap();
        verifier.bind(r).unwrap();
        delayed.bind(r).unwrap();
        for p in &mut grouped {
            p.bind(r).unwrap();
        }
        for p in &mut structured {
            p.bind(r).unwrap();
        }
        prefix *= c + r;
    }
    let repeated = point[0] * point[9];
    let expected = [repeated, point[1], repeated, point[1] + point[10], Q::ZERO];
    assert_eq!(packed.openings(&point).unwrap(), &expected[..3]);
    assert_eq!(
        dense.openings(&point, SelectorWeights::Split).unwrap(),
        &expected[..3]
    );
    assert_eq!(delayed.finish().unwrap(), expected);
    let three = [expected[1], expected[3], expected[4]];
    for p in grouped {
        assert_eq!(p.finish().unwrap(), three);
    }
    for p in structured {
        assert_eq!(p.finish().unwrap(), three);
    }
    let terminal = verifier.finish().unwrap();
    assert_eq!(terminal.point, point);
    terminal.check(&original, &expected).unwrap();
}
