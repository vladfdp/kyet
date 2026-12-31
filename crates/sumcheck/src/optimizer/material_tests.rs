use super::*;
use kyet_field::{Binary64 as B, F2};
use kyet_polynomial::MultilinearPoly;

const Y: Q = Q::new(B::ZERO, B::ONE);

#[test]
fn shared_affine_cuts_preserve_mixed_values_off_cube() {
    // f = y·bit + base, h = (1+y)·f + wide. Both cuts use f.
    // The ordinary product f·h and the square of wide must both survive.
    let circuit = Circuit::new(
        5,
        vec![
            Input(3),
            Input(1),
            Input(4),
            Constant(Y),
            Mul(0, 3),
            Add(4, 1),
            Constant(Q::ONE),
            Add(3, 6),
            Mul(5, 7),
            Add(8, 2),
            Mul(5, 9),
            Mul(2, 2),
            Add(10, 11),
            Input(0),
            Add(13, 1),
            Mul(14, 14),
        ],
        12,
    )
    .unwrap();
    for n in [1, 2, 3, 5] {
        let plan = Material::new(&circuit, n, false).unwrap().unwrap();
        assert_eq!(plan.sources(), [4]);
        assert_eq!(plan.count(), 2);
        assert_eq!(plan.circuit.degree_bound(), 2);
        assert_eq!(plan.program.len(), 10);
        let len = 1 << n;
        let bit = Mle::from_evaluations((0..len).map(|i| F2::from(i % 2 == 1)).collect()).unwrap();
        let base = Mle::from_evaluations((0..len).map(|i| B::from_bits(i * 5).unwrap()).collect())
            .unwrap();
        let wide = Mle::from_evaluations(
            (0..len)
                .map(|i| Q::new(B::ONE, B::from_bits(i * 17).unwrap()))
                .collect(),
        )
        .unwrap();
        let inputs = [
            Table::Bit(&bit),
            Table::Base(&base),
            Table::Bit(&bit),
            Table::Bit(&bit),
            Table::Extension(&wide),
        ];
        let forms = plan.columns(n, &inputs);
        let point = vec![Y; n];
        let f = Y * point[0] + base.evaluate_ext::<Q>(&point).unwrap();
        let x = wide.evaluate(&point).unwrap();
        let h = (Q::ONE + Y) * f + x;
        let values = [
            x,
            forms[0].evaluate(&point).unwrap(),
            forms[1].evaluate(&point).unwrap(),
        ];
        assert_eq!(values, [x, f, h]);
        assert_eq!(plan.circuit.evaluate(&values), Ok(f * h + x.square()));
    }
}

#[test]
fn high_fanout_does_not_multiply_the_savings() {
    let mut gates = vec![Input(0), Input(1), Add(0, 1), Constant(Y)];
    let mut deep = 0;
    for _ in 0..8 {
        gates.push(Mul(deep, 3));
        deep = gates.len() - 1;
    }
    let mut sum = deep;
    for _ in 0..16 {
        gates.push(Mul(deep, 2));
        gates.push(Add(sum, gates.len() - 1));
        sum = gates.len() - 1;
    }
    let circuit = Circuit::new(2, gates, sum).unwrap();
    // Both factors are heavily shared. Only the chain repays its preparation.
    let plan = Material::new(&circuit, 8, true).unwrap().unwrap();
    assert_eq!(plan.count(), 1);
    assert_eq!(plan.sources(), [0, 1]);
    assert_eq!(plan.program.len(), 10);
    assert_eq!(
        Material::new(&circuit, 8, false).unwrap().unwrap().count(),
        2
    );
    assert!(Material::new(&circuit, 1, true).unwrap().is_none());
}

#[test]
fn retained_shared_path_cancels_the_apparent_gain() {
    // x = y^4·a. The estimate for y·x clears the local threshold, but x
    // remains live through x+1, so only a single multiplication disappears.
    let circuit = Circuit::new(
        1,
        vec![
            Input(0),
            Constant(Y),
            Mul(0, 1),
            Mul(2, 1),
            Mul(3, 1),
            Mul(4, 1),
            Mul(5, 1),
            Constant(Q::ONE),
            Add(5, 7),
            Mul(6, 8),
        ],
        9,
    )
    .unwrap();
    let cuts = select(&circuit, 2, true);
    assert!(cuts[6] && !cuts[8]);
    assert!(Material::new(&circuit, 8, true).unwrap().is_none());
}

#[test]
fn no_nonlinear_cut_or_unbounded_column_payload() {
    let square = Circuit::new(1, vec![Input(0), Mul(0, 0)], 1).unwrap();
    assert!(Material::new(&square, 8, false).unwrap().is_none());
    let circuit = Circuit::new(
        4,
        vec![
            Input(0),
            Input(1),
            Add(0, 1),
            Input(2),
            Input(3),
            Add(3, 4),
            Mul(2, 5),
        ],
        6,
    )
    .unwrap();
    assert_eq!(
        Material::new(&circuit, 21, false).unwrap().unwrap().count(),
        2
    );
    assert_eq!(
        Material::new(&circuit, 22, false).unwrap().unwrap().count(),
        1
    );
    for n in [0, 23] {
        assert!(Material::new(&circuit, n, false).unwrap().is_none());
    }
    assert!(matches!(
        Material::new(&circuit, usize::BITS as usize, false),
        Err(Error::ResourceLimit)
    ));
}

#[test]
fn maximum_depth_affine_output_uses_one_column() {
    let mut gates = vec![Input(0), Input(1)];
    gates.extend((2..65_536).map(|i| Add(i - 1, 0)));
    let circuit = Circuit::new(2, gates, 65_535).unwrap();
    let plan = Material::new(&circuit, 8, true).unwrap().unwrap();
    assert!(plan.sources().is_empty());
    assert_eq!(plan.circuit.gates(), [Input(0)]);
    assert_eq!(plan.count(), 1);
    assert_eq!(plan.program.len(), 65_536);
}

#[test]
fn aggregate_counts_endpoint_pairs_by_id_and_slopes_by_gate() {
    // At N=16 a four-term sum costs 263 units to prepare, scan and fold.
    // Four distinct IDs save 18 × 15 units, three save only 16 × 15.
    // At N=8 all five slopes matter to clear 143 units with four IDs.
    for (ids, n, accept) in [
        (&[0, 1, 0, 2][..], 4, false),
        (&[0, 1, 3, 2], 4, true),
        (&[0, 1, 0, 2, 3], 3, true),
    ] {
        let mut gates: Vec<_> = ids.iter().copied().map(Input).collect();
        let mut sum = 0;
        for i in 1..ids.len() {
            gates.push(Add(sum, i));
            sum = gates.len() - 1;
        }
        let count = ids.iter().copied().max().unwrap() + 1;
        let c = Circuit::new(count, gates, sum).unwrap();
        assert!(select(&c, 1, true)[sum]);
        assert_eq!(Material::new(&c, n, true).unwrap().is_some(), accept);
        assert_eq!(Material::new(&c, n, false).unwrap().unwrap().count(), 1);
    }
}

#[test]
fn retained_aliases_still_require_one_pair() {
    // A separate product reads ID zero twice outside the affine sum.
    // Crediting that pair would accept width four. Deducting it twice
    // would reject width five.
    for width in [4, 5] {
        let mut gates: Vec<_> = (0..width).map(Input).collect();
        let mut sum = 0;
        for i in 1..width {
            gates.push(Add(sum, i));
            sum = gates.len() - 1;
        }
        let x = gates.len();
        gates.extend([Input(0), Input(0), Mul(x, x + 1), Mul(sum, x + 2)]);
        let c = Circuit::new(width, gates, x + 3).unwrap();
        assert!(select(&c, 1, true)[sum]);
        let filtered = Material::new(&c, 4, true).unwrap();
        assert_eq!(filtered.is_some(), width == 5);
        let forced = Material::new(&c, 4, false).unwrap().unwrap();
        assert_eq!(forced.sources(), [0]);
        assert_eq!(forced.count(), 1);
    }
}
