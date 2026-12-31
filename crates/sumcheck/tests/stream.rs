//! Packed inputs and reconstruction at every possible delay on small cubes.

mod oracle;

use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{
    Circuit, Error, Gate, PackedBits, Prover, Source, StreamingProver, Table, Verifier,
    initial_claim,
};
use oracle::{base, indexed, q, remaining, values};

#[test]
fn low_bit_first_packing_and_padding() {
    let bit = Mle::from_evaluations(
        (0..16)
            .map(|i| F2::from(matches!(i, 1 | 2 | 4 | 7 | 8 | 15)))
            .collect(),
    )
    .unwrap();
    let packed = PackedBits::pack(&bit);
    assert_eq!(packed.num_vars(), 4);
    assert_eq!(packed.bytes(), &[0x96, 0x81]);
    assert_eq!(
        PackedBits::from_bytes(4, vec![0x96, 0x81]),
        Ok(packed.clone())
    );
    for i in 0..16 {
        assert_eq!(Source::Packed(&packed).value(i), Table::Bit(&bit).value(i));
    }
    for (n, byte) in [(0, 1), (1, 3), (2, 15), (3, 255)] {
        let t = Mle::from_evaluations(vec![F2::ONE; 1 << n]).unwrap();
        assert_eq!(PackedBits::pack(&t).bytes(), &[byte]);
        assert_eq!(
            PackedBits::from_bytes(n, vec![byte]),
            Ok(PackedBits::pack(&t))
        );
    }
    for (n, bytes) in [
        (0, vec![]),
        (0, vec![2]),
        (1, vec![4]),
        (2, vec![16]),
        (3, vec![0, 0]),
        (4, vec![0]),
    ] {
        assert_eq!(PackedBits::from_bytes(n, bytes), Err(Error::Dimension));
    }
    assert_eq!(
        PackedBits::from_bytes(usize::BITS as usize, vec![]),
        Err(Error::ResourceLimit)
    );
}

#[test]
fn reject_mismatched_shapes_and_delays() {
    let c = Circuit::<Q>::new(1, vec![Gate::Input(0)], 0).unwrap();
    let bits = PackedBits::from_bytes(2, vec![5]).unwrap();
    let inputs = [Source::Packed(&bits)];
    assert!(matches!(
        StreamingProver::new(&c, 2, &[], 0),
        Err(Error::InputCount)
    ));
    assert!(matches!(
        StreamingProver::new(&c, 1, &inputs, 0),
        Err(Error::Dimension)
    ));
    assert!(matches!(
        StreamingProver::new(&c, 2, &inputs, 3),
        Err(Error::Dimension)
    ));
    assert!(matches!(
        StreamingProver::new(&c, usize::MAX, &inputs, 0),
        Err(Error::ResourceLimit)
    ));
    assert_eq!(
        StreamingProver::new(&c, 2, &inputs, 0).unwrap().finish(),
        Err(Error::Incomplete)
    );
}

#[test]
fn all_delays_and_rounds_match_independent_equality_weights() {
    // Includes repeated factors, a constant and a repeated input column.
    let terms: &[(Q, &[usize])] = &[
        (q(1, 3), &[1, 0, 2]),
        (Q::ONE, &[1, 1]),
        (q(2, 4), &[3, 4]),
        (q(9, 6), &[]),
    ];
    let circuit = Circuit::from_products(5, terms).unwrap();
    let point = [q(2, 1), Q::ONE, Q::ZERO, q(7, 5), q(11, 3)];
    for n in 0..=point.len() {
        let len = 1usize << n;
        let bits = Mle::from_evaluations((0..len).map(|i| F2::from(i % 3 != 1)).collect()).unwrap();
        let base_col =
            Mle::from_evaluations((0..len as u64).map(|i| base(i + 5)).collect()).unwrap();
        let wide =
            Mle::from_evaluations((0..len as u64).map(|i| q(2 * i + 7, 5 * i)).collect()).unwrap();
        let tables = [
            Table::Base(&base_col),
            Table::Bit(&bits),
            Table::Extension(&wide),
            Table::Bit(&bits),
            Table::Bit(&bits),
        ];
        let packed = PackedBits::pack(&bits);
        let mut sources = tables.map(Source::Dense);
        sources[1] = Source::Packed(&packed);
        sources[4] = Source::Packed(&packed);
        let expression = |v: &[Q]| indexed(terms, v);
        let expected = remaining(&tables, n, &[], &expression);
        for delay in 0..=n {
            let mut p = StreamingProver::new(&circuit, n, &sources, delay).unwrap();
            assert_eq!(p.initial_claim(), expected);
            let mut verifier = Verifier::new(&circuit, n, expected).unwrap();
            let mut dense = Prover::reference(&circuit, n, &tables).unwrap();
            for (i, &r) in point[..n].iter().enumerate() {
                assert_eq!(p.bind(r), Err(Error::MissingRound));
                let g = p.round_polynomial().unwrap();
                assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
                assert_eq!(g, dense.round_polynomial().unwrap());
                for bit_pattern in 0..=circuit.degree_bound() {
                    let x = q(bit_pattern as u64, 0);
                    let mut prefix = point[..i].to_vec();
                    prefix.push(x);
                    assert_eq!(g.evaluate(x), remaining(&tables, n, &prefix, &expression));
                }
                verifier.receive_round(g).unwrap();
                verifier.bind(r).unwrap();
                assert_eq!(
                    verifier.claim(),
                    remaining(&tables, n, &point[..=i], &expression)
                );
                p.bind(r).unwrap();
                dense.bind(r).unwrap();
            }
            assert_eq!(p.round_polynomial(), Err(Error::Finished));
            assert_eq!(p.bind(Q::ZERO), Err(Error::Finished));
            assert_eq!(p.initial_claim(), expected);
            let opened = values(&tables, &point[..n]);
            assert_eq!(p.finish().unwrap(), opened);
            assert_eq!(dense.finish().unwrap(), opened);
            verifier.finish().unwrap().check(&circuit, &opened).unwrap();
        }
    }
}

#[test]
fn higher_coordinates_combine_tiles_in_low_bit_order() {
    let n = 11;
    let size = 1u64 << n;
    let bits = Mle::from_evaluations((0..size).map(|i| F2::from(i % 11 < 4)).collect()).unwrap();
    let b = Mle::from_evaluations((0..size).map(|i| base(i * 19 + 1)).collect()).unwrap();
    let e = Mle::from_evaluations((0..size).map(|i| q(i * i, i + 3)).collect()).unwrap();
    let packed = PackedBits::pack(&bits);
    let tables = [Table::Bit(&bits), Table::Base(&b), Table::Extension(&e)];
    let sources = [
        Source::Packed(&packed),
        Source::Dense(tables[1]),
        Source::Dense(tables[2]),
    ];
    let point: Vec<_> = (0..n as u64).map(|i| q(3 * i + 1, i + 8)).collect();
    let c = Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])]).unwrap();
    let expected = values(&tables, &point);
    let sum = initial_claim(&c, n, &tables).unwrap();
    for delay in [7, 8, 9, 10, 11] {
        let mut p = StreamingProver::new(&c, n, &sources, delay).unwrap();
        assert_eq!(p.initial_claim(), sum);
        let mut dense = Prover::reference(&c, n, &tables).unwrap();
        for &r in &point {
            assert_eq!(p.round_polynomial(), dense.round_polynomial());
            p.bind(r).unwrap();
            dense.bind(r).unwrap();
        }
        assert_eq!(p.finish().unwrap(), expected);
    }
}

#[test]
fn empty_inputs_do_not_scan_a_virtual_cube() {
    let c = Circuit::new(0, vec![Gate::Constant(Q::ONE)], 0).unwrap();
    for n in [0, 1, usize::BITS as usize - 1] {
        for delay in [0, n] {
            let mut p = StreamingProver::new(&c, n, &[], delay).unwrap();
            assert_eq!(p.initial_claim(), if n == 0 { Q::ONE } else { Q::ZERO });
            for i in 0..n {
                let g = p.round_polynomial().unwrap();
                if i + 1 == n {
                    assert_eq!(g.coefficients(), &[Q::ONE]);
                } else {
                    assert!(g.coefficients().is_empty());
                }
                p.bind(Q::ONE).unwrap();
            }
            assert_eq!(p.finish(), Ok(vec![]));
        }
    }
}
