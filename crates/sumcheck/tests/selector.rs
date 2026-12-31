//! Recover individual openings, including cancellation and off-cube coordinates.
use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{Error, SelectorGroup, SelectorWeights::*};

#[test]
fn every_pattern_and_subset_matches_original_columns() {
    for n in [0, 1, 2, 7, 8, 9, 10] {
        let bits: Vec<_> = (0..8)
            .map(|j| {
                let values = (0..1usize << n)
                    .map(|i| F2::from((i ^ 0xa5) & (1 << j) != 0))
                    .collect();
                Mle::from_evaluations(values).unwrap()
            })
            .collect();
        let columns: Vec<_> = bits.iter().collect();
        let point: Vec<_> = (0..n)
            .map(|i| Q::new(B::from_bits(3 * i as u64 + 1).unwrap(), B::ONE))
            .collect();
        for size in 1..=8 {
            let group = SelectorGroup::new(&columns[..size]).unwrap();
            for point in [&point, &vec![Q::ZERO; n], &vec![Q::ONE; n]] {
                let widen = |column: &Mle<F2>| {
                    let values = column
                        .evaluations()
                        .iter()
                        .map(|&b| if bool::from(b) { Q::ONE } else { Q::ZERO })
                        .collect();
                    Mle::from_evaluations(values)
                        .unwrap()
                        .evaluate(point)
                        .unwrap()
                };
                let expected: Vec<_> = bits[..size].iter().map(widen).collect();
                for mode in [Dense, Split, Stream, Blocks] {
                    assert_eq!(group.openings(point, mode).unwrap(), expected);
                }
                assert_eq!(
                    widen(group.sum()),
                    expected.iter().fold(Q::ZERO, |a, &x| a + x)
                );
            }
        }
        let cancel = SelectorGroup::new(&[columns[0], columns[0]]).unwrap();
        assert!(cancel.sum().evaluations().iter().all(|b| *b == F2::ZERO));
        for mode in [Split, Blocks] {
            let opened = cancel.openings(&point, mode).unwrap();
            assert_eq!(opened[0], opened[1]);
        }
    }
}

#[test]
fn reject_invalid_group_or_point() {
    let a = Mle::from_evaluations(vec![F2::ONE]).unwrap();
    let b = Mle::from_evaluations(vec![F2::ONE, F2::ZERO]).unwrap();
    for columns in [&[][..], &[&a; 9]] {
        assert!(matches!(
            SelectorGroup::new(columns),
            Err(Error::InputCount)
        ));
    }
    assert!(matches!(
        SelectorGroup::new(&[&a, &b]),
        Err(Error::Dimension)
    ));
    let group = SelectorGroup::new(&[&b]).unwrap();
    assert_eq!(group.openings(&[], Stream), Err(Error::Dimension));
    assert_eq!(group.openings(&[], Blocks), Err(Error::Dimension));
}

#[test]
fn block_marginals_match_known_multilinear_columns_through_eighteen_variables() {
    for n in 0..=18 {
        let r: Vec<_> = (0..n)
            .map(|j| Q::new(B::from_bits(19 + 5 * j as u64).unwrap(), B::ONE))
            .collect();
        // Alternate columns depend on the two highest bits as well as a low bit.
        // This makes successive high blocks contribute different patterns.
        let top = if n >= 2 { 3usize << (n - 2) } else { 0 };
        let product = if n >= 2 { r[n - 1] * r[n - 2] } else { Q::ZERO };
        let mut columns = Vec::new();
        let mut expected = Vec::new();
        for j in 0..8 {
            let constant = j % 3 == 0;
            let with_top = j % 2 == 0;
            let values = (0..1usize << n)
                .map(|i| {
                    let low = i & (1 << j) != 0;
                    let high = top != 0 && (i & top) == top;
                    F2::from(constant ^ low ^ (with_top && high))
                })
                .collect();
            columns.push(Mle::from_evaluations(values).unwrap());
            let mut opening = r.get(j).copied().unwrap_or(Q::ZERO);
            if constant {
                opening += Q::ONE;
            }
            if with_top {
                opening += product;
            }
            expected.push(opening);
            let group = SelectorGroup::new(&columns.iter().collect::<Vec<_>>()).unwrap();
            assert_eq!(
                group.openings(&r, Blocks).unwrap(),
                expected,
                "n={n}, last={j}"
            );
        }
    }
}
