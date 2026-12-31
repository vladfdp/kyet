//! Shared-point evaluation. Keep controls once per shape, including when a
//! borrowed result is the baseline for more than one schedule comparison.

use super::{measure, reverse};
use kyet_field::{Binary64, Quadratic128};
use kyet_metal::{Evaluation, Layout, MetalContext};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};
use std::hint::black_box;

enum Case {
    Cpu,
    Resident,
    Trial(&'static str, Evaluation),
}

fn cases(n: usize, b: usize) -> Vec<Case> {
    use Case::*;
    use Layout::*;
    let base = Evaluation::default();
    let mut cases = vec![
        Cpu,
        Resident,
        Trial("borrowed", base),
        Trial("allocated", base),
        Trial(
            "compact",
            Evaluation {
                layout: Compact,
                ..base
            },
        ),
        Trial(
            "strided",
            Evaluation {
                layout: Strided,
                ..base
            },
        ),
        Trial(
            "combined",
            Evaluation {
                early: true,
                tail: 8,
                ..base
            },
        ),
    ];
    // C2. The r0 and some r4/r8 trials also serve as C3 and tail controls.
    if n == 16 && matches!(b, 1 | 4 | 16) {
        for remaining in [2, 4, 8, 12] {
            cases.push(Trial("borrowed", Evaluation { remaining, ..base }));
        }
    }
    if (n, b) == (16, 4) {
        cases.push(Trial(
            "separate",
            Evaluation {
                layout: Separate,
                ..base
            },
        ));
        for (name, layout) in [
            ("separate", Separate),
            ("compact", Compact),
            ("strided", Strided),
        ] {
            for remaining in [4, 8] {
                cases.push(Trial(
                    name,
                    Evaluation {
                        layout,
                        remaining,
                        ..base
                    },
                ));
            }
        }
    }
    if (n, b) == (20, 4) {
        for (name, private) in [("shared", false), ("private", true)] {
            cases.push(Trial(
                name,
                Evaluation {
                    private,
                    separate_output: true,
                    ..base
                },
            ));
        }
        for remaining in [4, 8] {
            cases.push(Trial("borrowed", Evaluation { remaining, ..base }));
        }
    }
    if b == 4 && matches!(n, 16 | 20) {
        cases.push(Trial(
            "early",
            Evaluation {
                early: true,
                ..base
            },
        ));
        for (name, tail) in [("tail2", 2), ("tail4", 4), ("tail8", 8), ("tail9", 9)] {
            cases.push(Trial(name, Evaluation { tail, ..base }));
        }
    }
    if reverse() {
        cases.reverse();
    }
    cases
}

// These trials all run at least four GPU coordinates. Two destinations
// reach their maximum capacities before tail fusion or handoff. Count the
// live Rust fixture, Metal payload, result and one CPU table at a time.
fn peak(s: usize, b: usize, config: Evaluation) -> usize {
    let metal = match config.layout {
        Layout::Borrowed if config.early => s + s / 2 + s / 4,
        Layout::Borrowed => 2 * s + s / 2,
        Layout::Separate => 2 * s,
        Layout::Compact => s + s / 2,
        Layout::Strided => s,
    };
    let output = 16 * b;
    let shared_result = if config.separate_output || config.private {
        output
    } else {
        0
    };
    let handoff = if config.remaining == 0 {
        0
    } else {
        16 << config.remaining
    };
    s + metal + output + shared_result + handoff
}

pub(super) fn run(
    gpu: &mut MetalContext,
    n: usize,
    b: usize,
    tables: &[Table<Binary64>],
    point: &[Quadratic128],
) {
    assert_eq!((n, b), (point.len(), tables.len()));
    assert!(n >= 16);
    let s = (8 * b) << n;
    let cpu = || {
        black_box(tables)
            .iter()
            .map(|table| table.evaluate_ext(black_box(point)).unwrap())
            .collect::<Vec<_>>()
    };
    gpu.clear();
    let expected = cpu();
    for case in cases(n, b) {
        gpu.clear();
        let (name, remaining) = match &case {
            Case::Cpu => ("cpu", 0),
            Case::Resident => ("resident", 0),
            Case::Trial(name, config) => (*name, config.remaining),
        };
        let id = format!("eval/n{n}/b{b}/{name}/r{remaining}");
        let check = |result: &Vec<Quadratic128>| assert_eq!(*result, expected, "{id}");
        match case {
            Case::Cpu => measure(&id, s + s / b + 16 * b, || (cpu(), None), check),
            Case::Resident => {
                let batch = gpu.pack(tables).unwrap();
                let config = Evaluation::default();
                measure(
                    &id,
                    peak(s, b, config),
                    || {
                        let result = gpu.trial(&batch, point, config).unwrap();
                        (result, gpu.gpu_seconds())
                    },
                    check,
                );
            }
            Case::Trial(_, config) => {
                measure(
                    &id,
                    peak(s, b, config),
                    || {
                        if name == "allocated" {
                            // Include retirement of the previous buffers in elapsed
                            // time. Keep pipelines warm across all schedules.
                            gpu.clear();
                        }
                        let batch = gpu.pack(tables).unwrap();
                        let result = if config.layout == Layout::Borrowed {
                            // Match the consumed path's explicit return of the input
                            // allocation. All variants repack on each timed call.
                            let answer = gpu.trial(&batch, point, config);
                            gpu.release(batch).unwrap();
                            answer
                        } else {
                            gpu.trial_owned(batch, point, config)
                        }
                        .unwrap();
                        (result, gpu.gpu_seconds())
                    },
                    check,
                );
            }
        }
    }
    gpu.clear();
}
