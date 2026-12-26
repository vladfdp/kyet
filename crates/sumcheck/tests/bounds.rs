//! Check representability without constructing a large witness or coefficient arena.

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{
    Circuit, CompressedRound, Error, Gate::*, Options, ProductKernel, Prover, Table, Verifier,
    initial_claim,
};

const Z: Q = Q::ZERO;
const O: Q = Q::ONE;

#[test]
fn dimensions_are_checked_before_shifting_or_allocating() {
    let c = Circuit::new(0, vec![Constant(O)], 0).unwrap();
    let bits = usize::BITS as usize;
    for n in [bits, bits + 1, usize::MAX] {
        assert_eq!(initial_claim(&c, n, &[]), Err(Error::ResourceLimit));
        assert!(matches!(Prover::new(&c, n, &[]), Err(Error::ResourceLimit)));
        assert!(matches!(Verifier::new(&c, n, Z), Err(Error::ResourceLimit)));
    }
    // A public dimension with no columns needs just the verifier point.
    let n = bits - 1;
    assert!(Prover::new(&c, n, &[]).is_ok());
    assert!(Verifier::new(&c, n, Z).is_ok());
    let c = Circuit::new(1, vec![Input(0)], 0).unwrap();
    let bit = Mle::from_evaluations(vec![F2::ONE]).unwrap();
    let tables = [Table::Bit(&bit)];
    assert!(matches!(Prover::new(&c, n, &tables), Err(Error::Dimension)));
    assert_eq!(initial_claim(&c, n, &tables), Err(Error::Dimension));
}

#[test]
fn exact_slot_limit_includes_unreachable_gates() {
    let mut gates = vec![Input(0)];
    gates.extend((0..10).map(|i| Mul(i, i)));
    // Input and ten squares use (1 + 2 + ... + 1024) + 11 slots.
    let spare = (1 << 20) - (2047 + 11);
    gates.extend(std::iter::repeat_n(Add(10, 0), spare / 1025));
    gates.extend(std::iter::repeat_n(Constant(Z), spare % 1025));
    assert_eq!(
        Circuit::new(1, gates.clone(), 10).unwrap().degree_bound(),
        1024
    );
    gates.push(Constant(Z));
    assert_eq!(Circuit::new(1, gates, 10), Err(Error::ResourceLimit));
    assert_eq!(
        Circuit::from_products(1, &[(Z, &[0; 1025])]),
        Err(Error::ResourceLimit)
    );
    assert_eq!(
        Circuit::new(65_537, vec![Constant(Z)], 0),
        Err(Error::ResourceLimit)
    );
}

#[test]
fn maximum_round_width_survives_reuse_and_compression() {
    // A=x₀x₁. The output A^1024 uses the maximum legal degree.
    let mut gates = vec![Input(0)];
    gates.extend((0..10).map(|i| Mul(i, i)));
    let c = Circuit::new(1, gates, 10).unwrap();
    let bit = Mle::from_evaluations(vec![F2::ZERO, F2::ZERO, F2::ZERO, F2::ONE]).unwrap();
    let tables = [Table::Bit(&bit)];
    let options = Options {
        prune: true,
        squares: true,
        fuse: true,
        product: ProductKernel::Interpolate,
        ..Default::default()
    };
    let mut p = Prover::with_options(&c, 2, &tables, options, Some(O)).unwrap();
    let mut v = Verifier::new(&c, 2, O).unwrap();
    let y = Q::new(B::ZERO, B::ONE);
    let mut prefix = O;
    for r in [y, y + O] {
        let g = p.round_polynomial().unwrap();
        let mut expected = vec![Z; 1025];
        expected[1024] = prefix.pow(1024);
        assert_eq!(g.coefficients(), expected);
        let message = CompressedRound::encode(&g, 1024).unwrap();
        assert_eq!(message.elements().len(), 1024);
        v.receive_compressed(message).unwrap();
        v.bind(r).unwrap();
        p.bind(r).unwrap();
        prefix *= r;
    }
    assert_eq!(p.finish().unwrap(), [prefix]);
    v.finish().unwrap().check(&c, &[prefix]).unwrap();
}
