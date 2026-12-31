//! Capacity boundaries without allocating the large folded tables they describe.

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{
    Circuit, Error, FormMode, FormProver, Gate::*, Prover, Source, StreamingProver, Table,
};

#[test]
fn first_fold_budget_counts_ids_even_for_aliases_and_dead_inputs() {
    // All IDs borrow the same 4 KiB column. A dense first bind would
    // nevertheless allocate 2^16 * 2^11 * 16 = 2^31 bytes of outputs.
    let bits = Mle::from_evaluations(vec![F2::ONE; 4096]).unwrap();
    let tables = vec![Table::Bit(&bits); 65_536];
    let sources = vec![Source::Dense(tables[0]); tables.len()];
    let c = Circuit::new(tables.len(), vec![Input(0)], 0).unwrap();
    let dense = Prover::new(&c, 12, &tables);
    let immediate = StreamingProver::new(&c, 12, &sources, 0);
    if usize::BITS == 32 {
        assert!(matches!(dense, Err(Error::ResourceLimit)));
        assert!(matches!(immediate, Err(Error::ResourceLimit)));
    } else {
        assert!(dense.is_ok());
        assert!(immediate.is_ok());
    }
    // With delay one the first stored tables would total only 2^30 bytes.
    assert!(StreamingProver::new(&c, 12, &sources, 1).is_ok());
    assert!(StreamingProver::new(&c, 12, &sources, 12).is_ok());
}

#[test]
fn exact_form_budget_charges_product_and_live_gates_before_cancellation() {
    let a = [Mle::from_evaluations(vec![B::ONE]).unwrap()];
    let c = Circuit::new(1, vec![Input(0), Mul(0, 0), Mul(1, 0)], 2).unwrap();
    // The three reachable gates each contribute one term. An odd number
    // of copies in the first factor preserves the original product.
    let ids = vec![0; 16_382];
    for mode in [FormMode::Materialize, FormMode::Recompute] {
        let fit: [&[usize]; 3] = [&ids[..16_381], &[0], &[0]];
        let p = FormProver::new(&c, &a, fit, mode, None).unwrap();
        assert_eq!(p.finish().unwrap(), [Q::ONE]);
        let over: [&[usize]; 3] = [&ids, &[0], &[0]];
        assert!(matches!(
            FormProver::new(&c, &a, over, mode, None),
            Err(Error::ResourceLimit)
        ));
    }
}

#[cfg(feature = "parallel")]
#[test]
fn maximum_degree_survives_uneven_workers_and_scheduled_claim_recovery() {
    use kyet_sumcheck::{Options, Verifier};
    let mut gates = vec![Input(0)];
    gates.extend((0..10).map(|i| Mul(i, i)));
    let c = Circuit::new(1, gates, 10).unwrap();
    let mut entries = vec![F2::ZERO; 16];
    entries[15] = F2::ONE;
    let a = Mle::from_evaluations(entries).unwrap();
    let columns = [Table::Bit(&a)];
    let y = Q::new(B::ZERO, B::ONE);
    // The column is x0*x1*x2*x3, so each round has one contributing suffix.
    for fuse in [false, true] {
        let opts = Options {
            squares: true,
            prune: true,
            fuse,
            ..Default::default()
        };
        let mut p = Prover::with_options(&c, 4, &columns, opts, Some(Q::ONE))
            .unwrap()
            .with_worker_cutoff(3, 1)
            .unwrap();
        let mut v = Verifier::new(&c, 4, Q::ONE).unwrap();
        let mut prefix = Q::ONE;
        for r in [y, y + Q::ONE, Q::ONE, y] {
            let g = p.round_polynomial().unwrap();
            let mut expected = vec![Q::ZERO; 1025];
            expected[1024] = prefix.pow(1024);
            assert_eq!(g.coefficients(), expected);
            v.receive_round(g).unwrap();
            v.bind(r).unwrap();
            p.bind(r).unwrap();
            prefix *= r;
        }
        assert_eq!(p.finish().unwrap(), [prefix]);
        v.finish().unwrap().check(&c, &[prefix]).unwrap();
    }
}

#[test]
fn first_fold_payload_accounts_for_every_input_id() {
    let c = Circuit::<Q>::new(10, vec![Input(0)], 0).unwrap();
    assert_eq!(c.first_fold_bytes(0), Ok(0));
    assert_eq!(c.first_fold_bytes(1), Ok(160));
    assert_eq!(c.first_fold_bytes(18), Ok(20 * 1024 * 1024));
    assert!(c.first_fold_bytes(usize::BITS as usize).is_err());
    let huge = Circuit::<Q>::new(65536, vec![Input(0)], 0).unwrap();
    assert_eq!(
        huge.first_fold_bytes(usize::BITS as usize - 2),
        Err(Error::ResourceLimit)
    );
    let constant = Circuit::<Q>::new(0, vec![Constant(Q::ONE)], 0).unwrap();
    assert_eq!(constant.first_fold_bytes(18), Ok(0));
}
