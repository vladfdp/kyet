//! Native claim-only scans for product statements.

use kyet_field::{
    Binary64 as B, Binary64ProductSum as Sum, BinaryField, ExtensionField, F2, Field,
    Quadratic128 as Q,
};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;

use crate::{
    Circuit, Error, Table,
    direct::{Dot, affine::Affine},
    inputs, kernels,
};

/// Computes a Boolean sum, trying typed products before the general row scan.
///
/// The result, column order and validation errors are those of [`crate::initial_claim`].
/// For a nonconstant table this scans products of two or three
/// Binary64 columns, three Quadratic128 columns or one of each input field
/// without allocation. Outer additions and multiplications by literal
/// constants are allowed, as are repeated factors. A repeated quadratic
/// in any input field uses the square of the column sum. Other cases use the
/// ordinary scan with one scalar per input and gate.
///
/// Use this when the statement needs the sum separately, for example before
/// batching. [`crate::Prover::prepare`] also constructs the first message.
pub fn direct_claim(
    circuit: &Circuit<Q>,
    num_vars: usize,
    tables: &[Table<'_>],
) -> Result<Q, Error> {
    let len = inputs::validate_shape(circuit, num_vars, tables)?;
    if len > 1 && matches!(circuit.degree_bound(), 2 | 3) {
        let root = Affine::peel(circuit);
        if root.scale.is_zero() {
            return Ok(Q::ZERO);
        }
        if let Some(sum) = typed(circuit, root.id, tables) {
            // The offset occurs an even number of times on a positive cube.
            return Ok(root.scaled(sum));
        }
    }
    super::scan(circuit, num_vars, tables, len)
}

// Keep the two-input case distinct so a square needs just one column load.
fn typed(c: &Circuit<Q>, id: usize, tables: &[Table<'_>]) -> Option<Q> {
    use Table::*;
    if let Some([i, j]) = kernels::product(c, id) {
        if i == j {
            fn square_sum<F: BinaryField>(a: &Mle<F>) -> F {
                a.evaluations().iter().fold(F::ZERO, |s, &x| s + x).square()
            }
            return Some(match tables[i] {
                Bit(a) => {
                    if bool::from(square_sum(a)) {
                        Q::ONE
                    } else {
                        Q::ZERO
                    }
                }
                Base(a) => Q::embed(square_sum(a)),
                Extension(a) => square_sum(a),
            });
        }
        let (Base(a), Base(b)) = (tables[i], tables[j]) else {
            return None;
        };
        let mut acc = Sum::ZERO;
        for (&x, &y) in pairs(a).iter().zip(pairs(b)) {
            acc.add_pair(x, y);
        }
        return Some(Q::embed(acc.finish()));
    }
    let mut t = kernels::triple_at(c, id)?.map(|i| tables[i]);
    t.sort_unstable_by_key(|v| match v {
        Bit(_) => 0,
        Base(_) => 1,
        Extension(_) => 2,
    });
    Some(match t {
        [Base(x), Base(a), Base(b)] => triple::<B, B, B, Sum>(x, a, b, |x, a| x * a),
        [Extension(x), Extension(a), Extension(b)] => {
            triple::<Q, Q, Q, [Sum; 3]>(x, a, b, |x, a| x * a)
        }
        [Bit(x), Base(a), Extension(b)] => {
            triple::<F2, B, Q, [Sum; 2]>(x, a, b, |x, a| if bool::from(x) { a } else { B::ZERO })
        }
        _ => return None,
    })
}

fn pairs<F: Field>(table: &Mle<F>) -> &[[F; 2]] {
    let (pairs, remainder) = table.evaluations().as_chunks::<2>();
    debug_assert!(remainder.is_empty());
    pairs
}

// Multiply the narrow factors first. Only the outer reductions are linear
// across vertices, so accumulate two fully formed inner products at a time.
fn triple<X: Field, L: Field, R: Field, D: Dot<L, R>>(
    x: &Mle<X>,
    a: &Mle<L>,
    b: &Mle<R>,
    mul: impl Fn(X, L) -> L,
) -> Q {
    let mut acc = D::EMPTY;
    for ((&x, &a), &b) in pairs(x).iter().zip(pairs(a)).zip(pairs(b)) {
        acc.add([mul(x[0], a[0]), mul(x[1], a[1])], b);
    }
    acc.finish()
}
