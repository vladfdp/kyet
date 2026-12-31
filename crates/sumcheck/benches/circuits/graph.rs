//! Deterministic circuits with different opportunities for sharing.
use kyet_field::{Binary64 as B, Quadratic128 as Q};
use kyet_sumcheck::{
    Circuit,
    Gate::{self, *},
};

pub(super) const NAMES: [&str; 10] = [
    "copies", "reversed", "shared", "grid", "cancel", "powers", "affine", "chain", "diamonds",
    "distinct",
];
pub(super) const K: usize = 24;

struct Graph(Vec<Gate<Q>>);

impl Graph {
    fn push(&mut self, g: Gate<Q>) -> usize {
        let id = self.0.len();
        self.0.push(g);
        id
    }

    fn scalar(&mut self, i: usize) -> usize {
        let x = (i as u64 + 2).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.push(Constant(Q::new(
            B::from_bits(x).unwrap(),
            B::from_bits(x.rotate_left(31)).unwrap(),
        )))
    }

    fn pair_sum(&mut self, mask: usize) -> usize {
        let a = self.push(if mask & 1 == 0 { Mul(0, 1) } else { Mul(1, 0) });
        let b = self.push(if mask & 2 == 0 { Mul(2, 3) } else { Mul(3, 2) });
        self.push(if mask & 4 == 0 { Add(a, b) } else { Add(b, a) })
    }

    fn sum(&mut self, terms: Vec<usize>) -> usize {
        terms
            .into_iter()
            .reduce(|a, b| self.push(Add(a, b)))
            .unwrap()
    }
}

// w scales live work, independently of the size of the Boolean cube.
pub(super) fn circuit(name: &str, w: usize) -> Circuit<Q> {
    let mut g = Graph((0..K).map(Input).collect());
    let mut terms = Vec::new();
    match name {
        "copies" | "reversed" | "shared" => {
            let common = g.pair_sum(0);
            for j in 0..2 * w {
                let v = if j == 0 || name == "shared" {
                    common
                } else {
                    g.pair_sum(if name == "reversed" { j } else { 0 })
                };
                let c = g.scalar(j);
                let t = g.push(Mul(4 + j % 20, c));
                terms.push(if name == "reversed" && j % 2 == 1 {
                    g.push(Mul(t, v))
                } else {
                    g.push(Mul(v, t))
                });
            }
        }
        "grid" => {
            let side = if w == 32 { 5 } else { 8 };
            for a in 0..side {
                for b in 8..8 + side {
                    for c in 16..16 + side {
                        let ab = g.push(Mul(a, b));
                        terms.push(g.push(Mul(ab, c)));
                    }
                }
            }
        }
        "cancel" => {
            for j in 0..w {
                let a = g.push(Mul(j % K, (j + 7) % K));
                let b = g.push(Add(a, (j + 2) % K));
                let c = g.scalar(j);
                let t = g.push(Mul(b, c));
                terms.push(t);
                if j % 4 != 3 {
                    let u = match j % 4 {
                        0 => t,
                        1 => g.push(Mul(b, c)),
                        _ => g.push(Mul(c, b)),
                    };
                    terms.push(u);
                }
            }
        }
        "powers" => {
            for j in 0..w {
                let c = g.scalar(j);
                let a = g.push(Mul(j % K, c));
                let mut v = g.push(Add(a, (j + 1) % K));
                for _ in 0..(2 + j % 3) {
                    v = g.push(Mul(v, v));
                }
                terms.push(v);
            }
        }
        "affine" => {
            // Long, reused affine boundaries. Pointwise materialization here
            // commutes with folding. The products below must remain gates.
            let mut forms = [0; 4];
            for (group, id) in forms.iter_mut().enumerate() {
                *id = group;
                for i in 0..w {
                    let c = g.scalar(i + group * w);
                    let term = g.push(Mul(c, (group + 7 * i) % K));
                    *id = g.push(Add(*id, term));
                }
            }
            for j in 0..w {
                let c = g.scalar(j + 4 * w);
                let v = g.push(Add(c, (j + 1) % K));
                terms.push(g.push(Mul(forms[j % 4], v)));
            }
        }
        "chain" => {
            let mut v = 0;
            for j in 0..2 * w {
                let z = g.scalar(j);
                let t = g.push(Mul(v, z));
                v = g.push(Add((j + 1) % K, t));
                if j % 16 == 15 {
                    terms.push(g.push(Mul(v, (j + 2) % K)));
                }
            }
        }
        "diamonds" => {
            let mut v = g.push(Mul(0, 1));
            for j in 0..w {
                let x = g.scalar(j);
                let y = g.scalar(j + w);
                let l = g.push(Mul(v, x));
                let r = g.push(Mul(v, y));
                let a = g.push(Add(l, (j + 2) % K));
                let b = g.push(Add(r, (j + 7) % K));
                v = g.push(Add(a, b));
            }
            terms.push(g.push(Mul(v, 3)));
        }
        "distinct" => {
            for i in 0..w {
                let a = g.scalar(3 * i);
                let b = g.scalar(3 * i + 1);
                let c = g.scalar(3 * i + 2);
                // Each cubic has a distinct triple, even after sorting its factors.
                let u = g.push(Add(a, i % 8));
                let v = g.push(Add(b, 8 + (i / 8) % 8));
                let z = g.push(Add(c, 16 + (i / 64) % 8));
                let uv = g.push(Mul(u, v));
                terms.push(g.push(Mul(uv, z)));
            }
        }
        _ => unreachable!(),
    }
    let out = g.sum(terms);
    Circuit::new(K, g.0, out).unwrap()
}

// Count actual live nodes, depth and number of reads of the busiest node.
pub(super) fn stats(c: &Circuit<Q>) -> [usize; 4] {
    let mut reads = vec![0usize; c.gates().len()];
    let mut depth = vec![0usize; reads.len()];
    reads[c.output()] = 1;
    for (i, &gate) in c.gates().iter().enumerate().rev() {
        if reads[i] > 0
            && let Add(a, b) | Mul(a, b) = gate
        {
            for j in [a, b] {
                reads[j] += 1;
                depth[j] = depth[j].max(depth[i] + 1);
            }
        }
    }
    [
        reads.len(),
        reads.iter().filter(|&&r| r != 0).count(),
        *depth.iter().max().unwrap(),
        *reads.iter().max().unwrap(),
    ]
}
