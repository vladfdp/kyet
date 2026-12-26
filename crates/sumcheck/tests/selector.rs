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
                for mode in [Dense, Split, Stream] {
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
        let opened = cancel.openings(&point, Split).unwrap();
        assert_eq!(opened[0], opened[1]);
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
}
