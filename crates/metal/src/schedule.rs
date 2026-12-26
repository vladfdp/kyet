//! Buffer and coordinate order for batched evaluation.

use crate::Error;

/// Ownership and storage of a packed batch during evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Preserve the input and alternate between two dense scratch buffers.
    Borrowed,
    /// Reuse the consumed input as the second dense destination.
    Separate,
    /// Overwrite pairs in place, then alternate with a half-size buffer.
    Compact,
    /// Overwrite pairs in place and keep all later outputs in even slots.
    Strided,
}

/// Operation encoded by one ordered dispatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Bind one coordinate of a base table into separate storage.
    Mixed,
    /// Replace each pair of base elements with its extension result.
    InPlace,
    /// Bind one coordinate of a dense extension table.
    Dense,
    /// Bind one coordinate into the first of each pair of live slots.
    Strided,
    /// Bind two initial coordinates in one pass over the base table.
    Early,
    /// Reduce each small extension table to a scalar within one group.
    Tail,
}

/// One dispatch on the flattened table-major batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pass {
    /// Shader operation.
    pub op: Op,
    /// Source buffer, with zero denoting the original allocation.
    pub src: usize,
    /// Destination buffer, equal to the source only for in-place operations.
    pub dst: usize,
    /// Index of the first point coordinate bound by this dispatch.
    pub level: usize,
    /// Number of 16-byte output slots written across all tables.
    pub count: usize,
    /// Distance between consecutive live input slots, in 16-byte units.
    pub stride: usize,
}

/// Returns an ordered schedule using at most one descriptor per coordinate.
///
/// The CPU binds the last `remaining` coordinates. Constants need no dispatch.
/// A nonconstant batch must run its mixed fold on the GPU. Fusion requires
/// borrowed storage, disjoint coordinate ranges and a full GPU finish for a
/// fused tail. Tail scratch holds at most 512 elements (nine coordinates).
/// Device allocation and pipeline limits are checked separately.
pub fn plan(
    batch: usize,
    n: usize,
    layout: Layout,
    remaining: usize,
    early: bool,
    tail: usize,
) -> Result<Vec<Pass>, Error> {
    if batch == 0
        || n >= usize::BITS as usize
        || (n == 0 && remaining != 0)
        || (n != 0 && remaining >= n)
        || ((early || tail != 0) && layout != Layout::Borrowed)
        || tail > 9
        || (tail != 0 && remaining != 0)
    {
        return Err(Error::Shape);
    }
    let entries = batch.checked_mul(1usize << n).ok_or(Error::Shape)?;
    // Base pairs become 16-byte slots. Every physical slot index, including
    // a strided one, must fit in the shader's uint even when count shrinks.
    if entries > isize::MAX as usize / 8 || entries / 2 > u32::MAX as usize {
        return Err(Error::Shape);
    }
    if n == 0 && !early && tail == 0 {
        return Ok(Vec::new());
    }
    let end = n - remaining;
    let first = if early { 2 } else { 1 };
    if end < first || tail > end - first {
        return Err(Error::Shape);
    }

    let (op, dst) = match layout {
        Layout::Borrowed if early => (Op::Early, 1),
        Layout::Borrowed | Layout::Separate => (Op::Mixed, 1),
        Layout::Compact | Layout::Strided => (Op::InPlace, 0),
    };
    let mut passes = vec![Pass {
        op,
        src: 0,
        dst,
        level: 0,
        count: entries >> first,
        stride: 1,
    }];
    let mut src = dst;
    for level in first..end {
        let dst = match layout {
            Layout::Borrowed => 3 - src, // alternate buffers 1 and 2
            Layout::Separate | Layout::Compact => 1 - src,
            Layout::Strided => 0,
        };
        let (op, count, stride) = if level == end - tail {
            (Op::Tail, batch, 1)
        } else if layout == Layout::Strided {
            (Op::Strided, entries >> (level + 1), 1 << (level - 1))
        } else {
            (Op::Dense, entries >> (level + 1), 1)
        };
        passes.push(Pass {
            op,
            src,
            dst,
            level,
            count,
            stride,
        });
        if op == Op::Tail {
            break;
        }
        src = dst;
    }
    Ok(passes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_shapes_and_overlapping_fusions() {
        use Layout::*;
        assert_eq!(plan(3, 0, Borrowed, 0, false, 0).unwrap(), []);
        check(3, 10, Borrowed, 0, false, 9);
        for result in [
            plan(1, 11, Borrowed, 0, false, 10),
            plan(0, 3, Borrowed, 0, false, 0),
            plan(usize::MAX, 1, Separate, 0, false, 0),
            plan(1, usize::MAX, Compact, 0, false, 0),
            plan(1, 0, Borrowed, 1, false, 0),
            plan(1, 0, Borrowed, 0, false, 1),
            plan(1, 1, Borrowed, 1, false, 0),
            plan(1, 2, Borrowed, 1, true, 0),
            plan(1, 2, Borrowed, 0, true, 1),
            plan(1, 4, Borrowed, 0, true, usize::MAX),
            plan(1, 4, Borrowed, 1, false, 1),
            plan(1, 4, Compact, 0, true, 0),
            plan(1, 4, Strided, 0, false, 2),
        ] {
            assert!(matches!(result, Err(Error::Shape)));
        }
    }

    // Mark each live slot with the first base element it represents. Verify
    // adjacency within each table, unique readers and the capacity of every
    // destination independently of the arithmetic.
    fn check(batch: usize, n: usize, layout: Layout, remaining: usize, early: bool, tail: usize) {
        use Layout::*;
        let passes = plan(batch, n, layout, remaining, early, tail).unwrap();
        let slots = batch << (n - 1);
        let caps = match layout {
            Borrowed => [slots, slots, slots / 2],
            Separate => [slots, slots, 0],
            Compact => [slots, slots / 2, 0],
            Strided => [slots, 0, 0],
        };
        let mut buffers = caps.map(|len| vec![usize::MAX; len]);
        for i in 0..slots {
            buffers[0][i] = 2 * i;
        }
        let mut bound = 0;
        for pass in passes {
            let Pass {
                op,
                src,
                dst,
                level,
                count,
                stride,
            } = pass;
            assert_eq!(level, bound);
            assert_eq!(src == dst, matches!(op, Op::InPlace | Op::Strided));
            if layout == Borrowed {
                assert_ne!(dst, 0);
            }
            let width = match op {
                Op::Mixed | Op::InPlace => 1,
                Op::Tail => 1 << tail,
                _ => 2,
            };
            let span = 1 << level.max(1);
            bound += match op {
                Op::Early => 2,
                Op::Tail => tail,
                _ => 1,
            };
            assert_eq!(count, batch << (n - bound));
            let mut used = vec![false; caps[src]];
            for i in 0..count {
                let start = i * width * stride;
                let first = i << bound;
                for j in 0..width {
                    let address = start + j * stride;
                    assert!(!used[address]);
                    used[address] = true;
                    assert_eq!(buffers[src][address], first + j * span);
                    assert_eq!((first + j * span) >> n, first >> n);
                }
                buffers[dst][if src == dst { start } else { i }] = first;
            }
        }
        assert_eq!(bound, n - remaining);
    }

    #[test]
    fn every_intermediate_stays_within_its_table_and_storage_budget() {
        use Layout::*;
        for batch in [1, 3] {
            for n in 1..=8 {
                for remaining in 0..n {
                    for layout in [Borrowed, Separate, Compact, Strided] {
                        check(batch, n, layout, remaining, false, 0);
                    }
                    if n - remaining >= 2 {
                        check(batch, n, Borrowed, remaining, true, 0);
                    }
                }
                for tail in 1..n {
                    check(batch, n, Borrowed, 0, false, tail);
                    if tail + 2 <= n {
                        check(batch, n, Borrowed, 0, true, tail);
                    }
                }
            }
        }
    }
}
