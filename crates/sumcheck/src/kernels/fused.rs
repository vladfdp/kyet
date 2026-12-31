//! Serial binding and construction of the next message in one pass.

use alloc::{vec, vec::Vec};

use kyet_field::{ExtensionField, Field, Quadratic128 as Q};

use crate::{Table, inputs::fold_bit};

/// Folds input pairs into owned extension columns and streams their endpoints.
pub(crate) fn first(
    tables: &[Table<'_>],
    entries: usize,
    r: Q,
    push: impl FnMut(&[(Q, Q)]),
) -> Vec<Vec<Q>> {
    let mut output: Vec<_> = (0..tables.len())
        .map(|_| Vec::with_capacity(entries / 2))
        .collect();
    visit(
        tables.len(),
        entries,
        |column, i| {
            let value = match tables[column] {
                Table::Bit(t) => {
                    let v = t.evaluations();
                    fold_bit(v[i], v[i + 1], r)
                }
                Table::Base(t) => {
                    let v = t.evaluations();
                    Q::embed(v[i]) + r.mul_base(v[i + 1] - v[i])
                }
                Table::Extension(t) => bind_pair(t.evaluations(), i, r),
            };
            output[column].push(value);
            value
        },
        push,
    );
    output
}

/// Folds in place and streams endpoints before truncating, retaining capacities.
pub(crate) fn later(tables: &mut [Vec<Q>], entries: usize, r: Q, push: impl FnMut(&[(Q, Q)])) {
    visit(
        tables.len(),
        entries,
        |column, i| {
            let values = &mut tables[column];
            let value = bind_pair(values, i, r);
            // Increasing even i ensures i/2 cannot overwrite an unread pair.
            values[i / 2] = value;
            value
        },
        push,
    );
    for values in tables {
        values.truncate(entries / 2);
    }
}

#[inline]
fn bind_pair(v: &[Q], i: usize, r: Q) -> Q {
    v[i] + r * (v[i + 1] - v[i])
}

/// Calls `fold` once per input pair and `push` once per next-round suffix.
fn visit(
    columns: usize,
    entries: usize,
    mut fold: impl FnMut(usize, usize) -> Q,
    mut push: impl FnMut(&[(Q, Q)]),
) {
    debug_assert!(entries >= 2 && entries.is_power_of_two());
    if entries == 2 {
        for column in 0..columns {
            fold(column, 0);
        }
        return;
    }
    // A constant contributes an even number of times until the last message.
    if columns == 0 && entries > 4 {
        return;
    }
    let mut pairs = vec![(Q::ZERO, Q::ZERO); columns];
    for i in (0..entries).step_by(4) {
        for (column, pair) in pairs.iter_mut().enumerate() {
            *pair = (fold(column, i), fold(column, i + 2));
        }
        push(&pairs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Circuit, Prover, round::Round};
    use kyet_field::{Binary64 as B, F2};
    use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;

    #[test]
    fn folds_and_cached_rounds_match_separate_passes_through_both_tails() {
        let b = |v| B::from_bits(v).unwrap();
        let y = Q::new(b(2), b(1 << 63));
        let circuit = Circuit::from_products(3, &[(y, &[0, 1, 2]), (Q::ONE, &[1, 1])]).unwrap();
        for n in 1..=6 {
            let entries = 1 << n;
            let bits = Mle::from_evaluations((0..entries).map(|i| F2::from(i % 3 == 1)).collect())
                .unwrap();
            let base =
                Mle::from_evaluations((0..entries).map(|i| b((i as u64) ^ (1 << 63))).collect())
                    .unwrap();
            let ext = Mle::from_evaluations(
                (0..entries)
                    .map(|i| Q::new(b(i as u64), b(i as u64 + 5)))
                    .collect(),
            )
            .unwrap();
            let inputs = [
                Table::Bit(&bits),
                Table::Base(&base),
                Table::Extension(&ext),
            ];
            let mut reference = Prover::reference(&circuit, n, &inputs).unwrap();
            reference.round_polynomial().unwrap();
            let mut columns = Vec::new();
            let mut separate: Vec<Mle<Q>> = Vec::new();
            for j in 0..n {
                let r = [y, Q::ZERO, Q::ONE][j % 3];
                let len = entries >> j;
                let mut next = Round::new(&circuit);
                let mut calls = 0;
                let push = |pairs: &[(Q, Q)]| {
                    next.push(pairs);
                    calls += 1;
                };
                if j == 0 {
                    columns = first(&inputs, len, r, push);
                    separate = inputs.iter().map(|t| t.first_fold(r)).collect();
                } else {
                    later(&mut columns, len, r, push);
                    for t in &mut separate {
                        t.fold_in_place(r).unwrap();
                    }
                }
                assert_eq!(calls, len / 4);
                assert_eq!(columns.len(), inputs.len());
                for (column, expected) in columns.iter().zip(&separate) {
                    assert_eq!(column, expected.evaluations());
                    assert!(column.capacity() >= entries / 2);
                }
                reference.bind(r).unwrap();
                if len > 2 {
                    assert_eq!(reference.round_polynomial().unwrap(), next.finish());
                }
            }
            assert_eq!(
                columns.iter().map(|v| v[0]).collect::<Vec<_>>(),
                reference.finish().unwrap()
            );
        }
    }

    #[test]
    fn no_columns_still_emit_a_final_constant() {
        let mut calls = 0;
        let mut tables = first(&[], 8, Q::ZERO, |_| panic!());
        later(&mut tables, 4, Q::ONE, |pairs| {
            assert!(pairs.is_empty());
            calls += 1;
        });
        later(&mut tables, 2, Q::ONE, |_| panic!());
        assert_eq!(calls, 1);
    }
}
