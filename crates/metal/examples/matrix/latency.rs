//! Single-pair latency control for the parallel mixed chains.
use super::{Inputs, Table, VARIANTS, binary64, measure, quadratic128, resident, reverse};
use kyet_field::{Binary64, ExtensionField, Field, Quadratic128};
use kyet_metal::MetalContext;
use std::{cell::RefCell, hint::black_box};

// Each new pair comprises the preceding output's two coordinates.
fn chain(pair: [Binary64; 2], r: Quadratic128, reps: u32) -> Quadratic128 {
    let mut value = Quadratic128::new(pair[0], pair[1]);
    for _ in 0..reps {
        let (a, b) = value.into_components();
        value = r.mul_base(a + b).add_base(a);
    }
    value
}

pub(super) fn run(gpu: &mut MetalContext) {
    let mut rng = Inputs::new(42);
    let pair = [binary64(&mut rng), binary64(&mut rng)];
    let r = quadratic128(&mut rng);
    let tables = [Table::from_evaluations(pair.to_vec()).unwrap()];
    let mut lengths = [1u32, 64, 256];
    let mut variants = VARIANTS;
    if reverse() {
        lengths.reverse();
        variants.reverse();
    }
    for reps in lengths {
        let mut expected = tables[0].fold_ext(r).unwrap();
        for _ in 1..reps {
            let (a, b) = expected.evaluations()[0].into_components();
            expected = Table::from_evaluations(vec![a, b])
                .unwrap()
                .fold_ext(r)
                .unwrap();
        }

        // A single CPU multiplication can fall below timer resolution. Time
        // 256 repetitions, restarting from the same pair each time. Divide
        // the elapsed time by 256 to obtain a per-chain CPU estimate.
        let control = || {
            const COPIES: usize = 256;
            let answers = RefCell::new([Quadratic128::ZERO; COPIES]);
            measure(
                &format!("latency/{reps}/cpu_x{COPIES}"),
                16 * (1 + COPIES),
                || {
                    for value in answers.borrow_mut().iter_mut() {
                        *value = chain(black_box(pair), black_box(r), black_box(reps));
                    }
                    ((), None)
                },
                |_| {
                    for &value in answers.borrow().iter() {
                        assert_eq!(value, expected.evaluations()[0]);
                    }
                },
            );
        };
        gpu.clear();
        if !reverse() {
            control();
        }
        // The shuffle pads its single useful thread to one full SIMD group.
        // Every other variant runs one thread. All maps are prepared outside timing.
        for (name, kernel) in variants {
            resident(
                gpu,
                &format!("latency/{reps}/{name}"),
                kernel,
                &tables,
                r,
                std::slice::from_ref(&expected),
                (1, 1, reps),
            );
        }
        gpu.clear();
        if reverse() {
            control();
        }
    }
}
