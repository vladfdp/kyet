//! Automatic worker selection must retain typed scans across serial tails.
#![cfg(feature = "parallel")]

use kyet_field::{Binary64 as B, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{Circuit, Direct, Prover, Table, initial_claim};

fn base(i: usize) -> B {
    B::from_bits((i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)).unwrap()
}

#[test]
fn automatic_workers_match_full_messages_through_uneven_partitions_and_serial_tails() {
    let n = 8;
    let a = Mle::from_evaluations((0..1 << n).map(base).collect()).unwrap();
    let b = Mle::from_evaluations((0..1 << n).map(|i| base(i + 11)).collect()).unwrap();
    let tables = [Table::Base(&a), Table::Base(&b)];
    for ids in [&[0, 0][..], &[0, 1], &[0, 1, 0]] {
        let c = Circuit::from_products(2, &[(Q::ONE, ids)]).unwrap();
        let sum = initial_claim(&c, n, &tables).unwrap();
        let mut reference = Prover::reference(&c, n, &tables).unwrap();
        let (generic_sum, generic) = Prover::prepare_generic_parallel(&c, n, &tables, 4).unwrap();
        assert_eq!(generic_sum, sum);
        let mut provers = [
            generic,
            Prover::generic(&c, n, &tables, Some(sum), 1).unwrap(),
            Prover::generic(&c, n, &tables, None, 3)
                .unwrap()
                .with_worker_cutoff(3, 5)
                .unwrap(),
            Prover::new(&c, n, &tables)
                .unwrap()
                .with_workers(1)
                .unwrap(),
            Prover::with_claim(&c, n, &tables, sum)
                .unwrap()
                .with_worker_cutoff(3, 5)
                .unwrap(),
            Prover::new(&c, n, &tables)
                .unwrap()
                .with_worker_cutoff(4, usize::MAX)
                .unwrap(),
            Prover::direct(&c, n, &tables, None, Direct::Simd)
                .unwrap()
                .with_direct_workers(3, 5)
                .unwrap(),
        ];
        for i in 0..n {
            let g = reference.round_polynomial().unwrap();
            let r = match i {
                1 => Q::ZERO,
                2 => Q::ONE,
                _ => Q::new(base(i + 3), base(i + 5)),
            };
            for p in &mut provers {
                assert_eq!(p.round_polynomial().unwrap(), g);
                p.bind(r).unwrap();
            }
            reference.bind(r).unwrap();
        }
        let openings = reference.finish().unwrap();
        for p in provers {
            assert_eq!(p.finish().unwrap(), openings);
        }
    }
}
