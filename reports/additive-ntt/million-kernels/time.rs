//! Compare complete compact transforms for field-only changes in one process.
use std::hint::black_box;
use std::time::Instant;
macro_rules! experiment {
    ($name:ident,$f:ident) => {
        fn $name(workers: usize, inv: bool, rounds: usize, reverse: bool) {
            type Control = field_base::$f;
            let bits = size_of::<Control>() * 8;
            let reference =
                poly_base::AdditiveNtt::<Control>::cantor(20, Control::from_bits(0).unwrap())
                    .unwrap();
            let mut input = vec![Control::from_bits(0).unwrap(); 1 << 20];
            let mut answer = input.clone();
            let mut seed = 0x5c31_8b82_14c2_771d_8b13_b515_490a_66ed_u128;
            macro_rules! plan {
                ($field:ident,$poly:ident,$obj:ident,$map:ident,$buf:ident) => {
                    let $obj = $poly::AdditiveNtt::<$field::$f>::cantor(
                        20,
                        $field::$f::from_bits(0).unwrap(),
                    )
                    .unwrap();
                    let $map = $obj.prepare_radix4();
                    let mut $buf = vec![$field::$f::from_bits(0).unwrap(); 1 << 20];
                };
            }
            plan!(field_base, poly_base, dom0, p0, x0);
            plan!(field_f, poly_f, dom1, p1, x1);
            plan!(field_fz, poly_fz, dom2, p2, x2);
            plan!(field_fza, poly_fza, dom3, p3, x3);
            plan!(field_fzas, poly_fzas, dom4, p4, x4);
            plan!(field_za, poly_za, dom5, p5, x5);
            let mut order = [0, 1, 2, 3, 4, 5];
            for round in 0..=rounds {
                for a in &mut input {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 43;
                    *a = Control::from_bits(seed as _).unwrap();
                }
                answer.copy_from_slice(&input);
                if inv {
                    reference.inverse(&mut answer).unwrap()
                } else {
                    reference.forward(&mut answer).unwrap()
                }
                for i in (1..order.len()).rev() {
                    seed ^= seed << 5;
                    seed ^= seed >> 13;
                    seed ^= seed << 9;
                    order.swap(i, seed as usize % (i + 1));
                }
                for pos in 0..order.len() {
                    let which = order[if reverse { order.len() - pos - 1 } else { pos }];
                    macro_rules! time {
                        ($field:ident,$plan:ident,$buf:ident) => {{
                            for (a, b) in $buf.iter_mut().zip(&input) {
                                *a = $field::$f::from_bits(b.to_bits()).unwrap();
                            }
                            let out = black_box(&mut $buf[..]);
                            let timer = Instant::now();
                            match (workers, inv) {
                                (1, false) => $plan.forward(out),
                                (1, true) => $plan.inverse(out),
                                (_, false) => $plan.forward_parallel(out),
                                (_, true) => $plan.inverse_parallel(out),
                            }
                            .unwrap();
                            let ns = timer.elapsed().as_nanos();
                            assert!(
                                out.iter()
                                    .zip(&answer)
                                    .all(|(a, b)| a.to_bits() == b.to_bits())
                            );
                            ns
                        }};
                    }
                    let ns = match which {
                        0 => time!(field_base, p0, x0),
                        1 => time!(field_f, p1, x1),
                        2 => time!(field_fz, p2, x2),
                        3 => time!(field_fza, p3, x3),
                        4 => time!(field_fzas, p4, x4),
                        _ => time!(field_za, p5, x5),
                    };
                    if round > 0 {
                        let mode = ["base", "f", "fz", "fza", "fzas", "za"][which];
                        println!(
                            "{bits}\t{workers}\t{}\t{}\t{round}\t{pos}\t{mode}\t{ns}",
                            u8::from(inv),
                            u8::from(reverse)
                        );
                    }
                }
            }
        }
    };
}
experiment!(small, Binary64);
experiment!(large, Binary128);
fn main() {
    let args: Vec<_> = std::env::args()
        .skip(1)
        .map(|s| s.parse::<usize>().unwrap())
        .collect();
    let (workers, rounds, rev) = (args[0], args[1], args[2] != 0);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .unwrap();
    println!("bits\tworkers\tinverse\treverse\tround\tposition\tmode\tns");
    pool.install(|| {
        for j in 0..4 {
            let i = if rev { 3 - j } else { j };
            let bench = if i < 2 { small } else { large };
            bench(workers, i % 2 == 1, rounds, rev);
        }
    });
}
