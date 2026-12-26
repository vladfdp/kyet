//! Recheck the public converter against the measured compact Taylor candidate.
//! Build from the repository root with the flags in alternatives.md.
#[allow(dead_code)]
#[path = "../../../crates/polynomial/examples/ntt_alternatives/taylor.rs"]
mod taylor;
use kyet_field::{Binary64, Binary128, BinaryField};
use kyet_polynomial::AdditiveNtt;
use std::{hint::black_box, time::Instant};

fn measure<F: BinaryField>(m: usize, word: impl Fn(u128) -> F, reverse: bool) {
    let n = 1 << m;
    let basis = (0..m).map(|i| word(1 << i)).collect::<Vec<_>>();
    let plan = AdditiveNtt::new(&basis, word(0x7a23_f09a_3391_ef53_ef28_23e2_24c5_b348)).unwrap();
    let frozen = taylor::Taylor::new(&plan, true);
    let promoted = plan.prepare_monomial();
    let monomials = (0..n)
        .map(|i| word((i as u128).wrapping_mul(0x71ac253ed27438af_42e62bf88a698c5b)))
        .collect::<Vec<_>>();
    let mut novel = monomials.clone();
    plan.monomial_to_novel(&mut novel).unwrap();
    let mut buf = novel.clone();
    for inv in [reverse, !reverse] {
        let (input, expected) = if inv {
            (&novel, &monomials)
        } else {
            (&monomials, &novel)
        };
        let mut times = [[0u128; 11]; 3];
        for round in 0..=11 {
            for j in 0..3 {
                let mode = (j + round) % 3;
                let mode = if reverse { 2 - mode } else { mode };
                buf.copy_from_slice(input);
                let x = black_box(&mut buf);
                let t = Instant::now();
                match (inv, mode) {
                    (false, 0) => plan.monomial_to_novel(x).unwrap(),
                    (true, 0) => plan.novel_to_monomial(x).unwrap(),
                    (false, 1) => frozen.convert::<false, 2>(x),
                    (true, 1) => frozen.convert::<true, 2>(x),
                    (false, _) => promoted.monomial_to_novel(x).unwrap(),
                    (true, _) => promoted.novel_to_monomial(x).unwrap(),
                }
                black_box(&buf);
                let ns = t.elapsed().as_nanos();
                assert!(&buf == expected);
                if round > 0 {
                    times[mode][round - 1] = ns;
                }
            }
        }
        let op = if inv { "to_monomial" } else { "from_monomial" };
        for (name, row) in ["ordinary", "compact", "prepared"].into_iter().zip(times) {
            print!("{}\t{m}\t{op}\t{name}", F::DEGREE);
            for t in row {
                print!("\t{t}");
            }
            println!();
        }
    }
}

fn main() {
    let reverse = std::env::args().any(|a| a == "--reverse");
    print!("bits\tlog_n\toperation\tmethod");
    for i in 1..=11 {
        print!("\tns_{i}");
    }
    println!();
    let mut cases = [(64, 12), (64, 16), (128, 12), (128, 16)];
    if reverse {
        cases.reverse();
    }
    for (bits, m) in cases {
        if bits == 64 {
            measure(m, |v| Binary64::from_bits(v as u64).unwrap(), reverse);
        } else {
            measure(m, |v| Binary128::from_bits(v).unwrap(), reverse);
        }
    }
}
