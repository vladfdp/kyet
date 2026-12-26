//! Tiny-cube reference using original vertices and explicit equality weights.

use kyet_field::{Binary64 as B, Field, Quadratic128 as Q};
use kyet_sumcheck::Table;

pub(super) fn base(bits: u64) -> B {
    B::from_bits(bits).unwrap()
}

pub(super) fn q(a: u64, b: u64) -> Q {
    Q::new(base(a), base(b))
}

fn bit(word: usize, index: usize) -> Q {
    if word & (1 << index) == 0 {
        Q::ZERO
    } else {
        Q::ONE
    }
}

pub(super) fn values(tables: &[Table<'_>], point: &[Q]) -> Vec<Q> {
    let mut values = vec![Q::ZERO; tables.len()];
    for vertex in 0..1 << point.len() {
        let weight = point.iter().enumerate().fold(Q::ONE, |w, (i, &x)| {
            w * if bit(vertex, i).is_one() {
                x
            } else {
                Q::ONE - x
            }
        });
        for (sum, table) in values.iter_mut().zip(tables) {
            let at_vertex = match table {
                Table::Bit(t) => {
                    if bool::from(t.evaluations()[vertex]) {
                        Q::ONE
                    } else {
                        Q::ZERO
                    }
                }
                Table::Base(t) => Q::new(t.evaluations()[vertex], B::ZERO),
                Table::Extension(t) => t.evaluations()[vertex],
            };
            *sum += weight * at_vertex;
        }
    }
    values
}

// Fix the prefix, then sum the ordinary expression over every Boolean suffix.
pub(super) fn remaining(
    tables: &[Table<'_>],
    n: usize,
    prefix: &[Q],
    expression: &impl Fn(&[Q]) -> Q,
) -> Q {
    let free = n - prefix.len();
    let mut sum = Q::ZERO;
    for suffix in 0..1 << free {
        let mut point = prefix.to_vec();
        point.extend((0..free).map(|i| bit(suffix, i)));
        sum += expression(&values(tables, &point));
    }
    sum
}

pub(super) fn indexed(terms: &[(Q, &[usize])], inputs: &[Q]) -> Q {
    terms.iter().fold(Q::ZERO, |sum, &(weight, ids)| {
        sum + ids.iter().fold(weight, |p, &id| p * inputs[id])
    })
}
