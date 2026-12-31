//! Packed selector sums and byte-indexed equality weights.

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Circuit, Direct, Error, Gate::*, PackedBits, PackedSelectors, Prover, Table, Verifier,
    initial_claim,
};

fn base(i: usize) -> B {
    B::from_bits((i as u64).wrapping_mul(0xda94_2042_e4dd_58b5)).unwrap()
}

fn point(n: usize) -> Vec<Q> {
    (0..n)
        .map(|i| Q::new(base(2 * i + 1), base(2 * i + 2)))
        .collect()
}

fn evaluate(t: &[F2], point: &[Q]) -> Q {
    let v = t
        .iter()
        .map(|&bit| if bool::from(bit) { Q::ONE } else { Q::ZERO })
        .collect();
    Mle::from_evaluations(v).unwrap().evaluate(point).unwrap()
}

#[test]
fn all_byte_masks_padding_and_bucket_threshold() {
    // At 11 variables every mask occurs once in each column.
    for n in [0, 1, 2, 3, 4, 9, 10, 11, 12] {
        let dense: Vec<_> = (0..8)
            .map(|j| {
                let entries = (0usize..1 << n)
                    .map(|i| {
                        let mask = ((i / 8) as u8).wrapping_mul(47).wrapping_add(j * 29);
                        F2::from((mask >> (i % 8)) & 1 != 0)
                    })
                    .collect();
                Mle::from_evaluations(entries).unwrap()
            })
            .collect();
        let packed: Vec<_> = dense.iter().map(PackedBits::pack).collect();
        let refs: Vec<_> = packed.iter().collect();
        let group = PackedSelectors::new(&refs).unwrap();
        for (i, &bit) in group.sum().evaluations().iter().enumerate() {
            assert_eq!(
                bit,
                dense.iter().fold(F2::ZERO, |s, t| s + t.evaluations()[i])
            );
        }
        let alternating = (0..n)
            .map(|i| if i % 2 == 0 { Q::ONE } else { Q::ZERO })
            .collect();
        for r in [point(n), alternating] {
            let opened = group.openings(&r).unwrap();
            let expected: Vec<_> = dense
                .iter()
                .map(|t| evaluate(t.evaluations(), &r))
                .collect();
            assert_eq!(opened, expected);
            assert_eq!(
                evaluate(group.sum().evaluations(), &r),
                opened.iter().fold(Q::ZERO, |s, &x| s + x)
            );
            let repeated = PackedSelectors::new(&[refs[1], refs[1]]).unwrap();
            assert_eq!(repeated.openings(&r).unwrap(), [opened[1], opened[1]]);
            assert!(repeated.sum().evaluations().iter().all(Field::is_zero));
        }
    }
}

#[test]
fn folded_parity_messages_and_all_original_openings_match() {
    let n = 5;
    let r = point(n);
    let len = 1 << n;
    let bits: Vec<_> = (0..8)
        .map(|j| {
            let entries = (0..len).map(|i| F2::from((i + 1) % (j + 2) == 0)).collect();
            Mle::from_evaluations(entries).unwrap()
        })
        .collect();
    let packed: Vec<_> = bits.iter().map(PackedBits::pack).collect();
    let group = PackedSelectors::new(&packed.iter().collect::<Vec<_>>()).unwrap();
    let b = Mle::from_evaluations((0..len).map(base).collect()).unwrap();
    let e = Mle::from_evaluations(point(len)).unwrap();
    let mut tables: Vec<_> = bits.iter().map(Table::Bit).collect();
    tables.extend([Table::Base(&b), Table::Extension(&e)]);
    let mut gates: Vec<_> = (0..10).map(Input).collect();
    gates.push(Add(0, 1));
    gates.extend((2..8).map(|i| Add(i + 8, i)));
    gates.extend([Mul(16, 8), Mul(17, 9)]);
    let original = Circuit::new(10, gates, 18).unwrap();
    let reduced = Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])]).unwrap();
    let inputs = [
        Table::Bit(group.sum()),
        Table::Base(&b),
        Table::Extension(&e),
    ];
    let (sum, mut p) = Prover::prepare_direct(&reduced, n, &inputs, Direct::Deferred).unwrap();
    assert_eq!(sum, initial_claim(&original, n, &tables).unwrap());
    let mut other = Prover::reference(&original, n, &tables).unwrap();
    let mut v = Verifier::new(&original, n, sum).unwrap();
    for &challenge in &r {
        let g = p.round_polynomial().unwrap();
        assert_eq!(g, other.round_polynomial().unwrap());
        v.receive_round(g).unwrap();
        v.bind(challenge).unwrap();
        p.bind(challenge).unwrap();
        other.bind(challenge).unwrap();
    }
    let final_three = p.finish().unwrap();
    let mut values = group.openings(&r).unwrap();
    assert_eq!(final_three[0], values.iter().fold(Q::ZERO, |s, &x| s + x));
    values.extend_from_slice(&final_three[1..]);
    assert_eq!(values, other.finish().unwrap());
    let independent: Vec<_> = tables
        .iter()
        .map(|t| {
            let wide = (0..len).map(|i| t.value(i)).collect();
            Mle::from_evaluations(wide).unwrap().evaluate(&r).unwrap()
        })
        .collect();
    assert_eq!(values, independent);
    v.finish().unwrap().check(&original, &independent).unwrap();
}

#[test]
fn reject_invalid_group_shapes() {
    let a = PackedBits::from_bytes(1, vec![2]).unwrap();
    let b = PackedBits::from_bytes(2, vec![5]).unwrap();
    assert!(matches!(PackedSelectors::new(&[]), Err(Error::InputCount)));
    assert!(matches!(
        PackedSelectors::new(&[&a; 9]),
        Err(Error::InputCount)
    ));
    assert!(matches!(
        PackedSelectors::new(&[&a, &b]),
        Err(Error::Dimension)
    ));
    let single = PackedSelectors::new(&[&a]).unwrap();
    assert_eq!(single.openings(&[]), Err(Error::Dimension));
    let y = Q::new(B::ZERO, B::ONE);
    assert_eq!(single.openings(&[y]).unwrap(), [y]);
}
