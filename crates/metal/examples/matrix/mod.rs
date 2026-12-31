use super::common::{Inputs, binary64, quadratic128};
use kyet_field::{Binary64, Quadratic128};
use kyet_metal::{Kernel, MetalContext};
use kyet_polynomial::MultilinearEvaluationPolynomial as Table;
use std::{cell::RefCell, hint::black_box, time::Instant};

mod crossover;
mod eval;
mod latency;
mod maps;
mod micro;

const VARIANTS: [(&str, Kernel); 10] = [
    ("ref32", Kernel::Ref32),
    ("ref64", Kernel::Ref64),
    ("kara", Kernel::Kara),
    ("win1", Kernel::Window(1)),
    ("win2", Kernel::Window(2)),
    ("win4", Kernel::Window(4)),
    ("win8", Kernel::Window(8)),
    ("win16", Kernel::Window(16)),
    ("scan", Kernel::Scan),
    ("shuffle", Kernel::Shuffle),
];

fn reverse() -> bool {
    std::env::args().any(|arg| arg == "--reverse")
}
fn smoke() -> bool {
    std::env::args().any(|arg| arg == "--test")
}

fn record(id: &str, start: Instant, device: Option<f64>, bytes: usize, sample: usize) {
    let elapsed = start.elapsed().as_nanos();
    let interval = (device.unwrap_or_default() * 1e9).round() as u64;
    println!("{id}\t{elapsed}\t{interval}\t{bytes}\t{sample}");
}

// Sample zero warms each individual path and is retained for auditing.
// Check every result outside the timed interval, before publishing a row.
fn measure<T>(
    id: &str,
    bytes: usize,
    mut work: impl FnMut() -> (T, Option<f64>),
    check: impl Fn(&T),
) {
    if smoke() {
        check(&work().0);
        return;
    }
    for sample in 0..=5 {
        let start = Instant::now();
        let (output, device) = black_box(work());
        let elapsed = start.elapsed().as_nanos();
        check(&output);
        let interval = (device.unwrap_or_default() * 1e9).round() as u64;
        println!("{id}\t{elapsed}\t{interval}\t{bytes}\t{sample}");
    }
}

fn table_bytes(kernel: Kernel) -> usize {
    match kernel {
        Kernel::Window(k) => 256 * k,
        Kernel::Scan | Kernel::Shuffle => 256,
        _ => 0,
    }
}

fn resident(
    gpu: &mut MetalContext,
    id: &str,
    kernel: Kernel,
    tables: &[Table<Binary64>],
    r: Quadratic128,
    expected: &[Table<Quadratic128>],
    launch: (usize, usize, u32),
) {
    gpu.clear();
    let s = tables.len() * tables[0].evaluations().len() * 8;
    let input = gpu.pack(tables).unwrap();
    let map = gpu.prepare(kernel, r).unwrap();
    let ctx = RefCell::new(gpu);
    let output = RefCell::new(None);
    let (widths, outputs, reps) = launch;
    measure(
        id,
        3 * s + table_bytes(kernel),
        || {
            let mut gpu = ctx.borrow_mut();
            let out = gpu
                .fold_prepared_public(&input, &map, widths, outputs, reps)
                .unwrap()
                .unwrap();
            output.replace(Some(out));
            ((), gpu.gpu_seconds())
        },
        |_| {
            let out = output.take().unwrap();
            let mut gpu = ctx.borrow_mut();
            assert_eq!(gpu.read(&out).unwrap(), expected, "{id}");
            gpu.release(out).unwrap();
        },
    );
}

fn mixed(gpu: &mut MetalContext) {
    let mut inputs = Inputs::new(42);
    let tables = [Table::from_evaluations(inputs.table(4096, binary64)).unwrap()];
    let r = quadratic128(&mut inputs);
    let first = tables[0].fold_ext(r).unwrap();
    let mut chain = first.clone();
    for _ in 1..64 {
        let words = chain
            .evaluations()
            .iter()
            .flat_map(|x| {
                let (a, b) = x.into_components();
                [a, b]
            })
            .collect();
        chain = Table::from_evaluations(words).unwrap().fold_ext(r).unwrap();
    }
    let mut variants = VARIANTS;
    if reverse() {
        variants.reverse()
    }
    for (name, kernel) in variants {
        gpu.clear();
        let bytes = table_bytes(kernel);
        if bytes != 0 {
            let input = gpu.pack(&tables).unwrap();
            let ctx = RefCell::new(&mut *gpu);
            measure(
                &format!("prepare/{name}"),
                2 * bytes,
                || (ctx.borrow().prepare(kernel, black_box(r)).unwrap(), None),
                |map| {
                    let mut gpu = ctx.borrow_mut();
                    let out = gpu
                        .fold_prepared_public(&input, map, 1, 1, 1)
                        .unwrap()
                        .unwrap();
                    assert_eq!(gpu.read(&out).unwrap()[0], first);
                    gpu.release(out).unwrap();
                },
            );
        }
        for (kind, reps, value) in [("independent", 1, &first), ("chain", 64, &chain)] {
            resident(
                gpu,
                &format!("mixed/{name}/{kind}"),
                kernel,
                &tables,
                r,
                std::slice::from_ref(value),
                (1, 1, reps),
            );
        }
    }
}

fn folds(gpu: &mut MetalContext, n: usize, b: usize, tables: &[Table<Binary64>], r: Quadratic128) {
    let s = (8 * b) << n;
    let cpu = || {
        black_box(tables)
            .iter()
            .map(|t| t.fold_ext(black_box(r)).unwrap())
            .collect::<Vec<_>>()
    };
    let expected = cpu();
    let check = |out: &Vec<_>| assert_eq!(*out, expected);
    let prefix = format!("fold/n{n}/b{b}");
    if initial_shape(n, b) {
        transfers(gpu, tables, &expected, r, s, &prefix);
    }
    let baseline = || measure(&format!("{prefix}/cpu"), 2 * s, || (cpu(), None), check);
    gpu.clear();
    if !reverse() {
        baseline()
    }
    let mut variants = VARIANTS;
    if reverse() {
        variants.reverse()
    }
    let initial = initial_shape(n, b);
    for (name, kernel) in variants {
        if !initial && !matches!(kernel, Kernel::Kara | Kernel::Window(16)) {
            continue;
        }
        let bytes = table_bytes(kernel);
        let mut modes = vec!["fresh", "reuse", "resident"];
        if bytes != 0 && initial {
            modes.push("rebuild");
        }
        if kernel == Kernel::Kara {
            modes.push("owned")
        }
        if reverse() {
            modes.reverse()
        }
        for mode in modes {
            let id = format!("{prefix}/{name}/{mode}");
            gpu.clear();
            if mode == "resident" {
                resident(gpu, &id, kernel, tables, r, &expected, (1, 1, 1));
                continue;
            }
            let map = (mode == "reuse").then(|| gpu.prepare(kernel, r).unwrap());
            let peak = if mode == "owned" {
                3 * s
            } else {
                4 * s + bytes
            };
            measure(
                &id,
                peak,
                || {
                    if mode == "fresh" {
                        gpu.clear();
                    }
                    let input = gpu.pack(black_box(tables)).unwrap();
                    let prepared;
                    let output = if mode == "owned" {
                        gpu.fold_ext_owned(input, r).unwrap().unwrap()
                    } else {
                        let active = if let Some(m) = &map {
                            m
                        } else {
                            prepared = gpu.prepare(kernel, black_box(r)).unwrap();
                            &prepared
                        };
                        let out = gpu
                            .fold_prepared_public(&input, active, 1, 1, 1)
                            .unwrap()
                            .unwrap();
                        gpu.release(input).unwrap();
                        out
                    };
                    let result = gpu.read(&output).unwrap();
                    gpu.release(output).unwrap();
                    (result, gpu.gpu_seconds())
                },
                check,
            );
        }
        if b == 4 && n <= 22 && matches!(kernel, Kernel::Kara | Kernel::Window(16)) {
            let (width, limit) = gpu.limits(kernel).unwrap();
            let mut geometry: Vec<_> = [1, 2, 4, 8]
                .into_iter()
                .filter(|w| w * width <= limit)
                .flat_map(|w| [1, 2, 4].map(|p| (w, p)))
                .collect();
            if reverse() {
                geometry.reverse()
            }
            for (w, p) in geometry {
                resident(
                    gpu,
                    &format!("tune/n{n}/b{b}/{name}/w{w}/p{p}"),
                    kernel,
                    tables,
                    r,
                    &expected,
                    (w, p, 1),
                );
            }
        }
    }
    gpu.clear();
    if reverse() {
        baseline()
    }
}

pub(super) fn run() {
    let timed = !smoke();
    if timed {
        println!("case\twall_ns\tgpu_ns\tpeak_bytes\tsample");
    }
    let start = Instant::now();
    let mut gpu = MetalContext::new().unwrap();
    if timed {
        record("setup/context", start, None, 0, 1)
    }
    eprintln!("MSL 3.0 {:?}", gpu.device_info());
    let start = Instant::now();
    let limits = gpu.probe().unwrap();
    if timed {
        record("setup/probe", start, gpu.gpu_seconds(), 16, 1)
    }
    eprintln!("probe {limits:?}");
    for (name, kernel) in VARIANTS {
        let start = Instant::now();
        let geometry = gpu.limits(kernel).unwrap();
        if timed {
            record(&format!("setup/{name}"), start, None, 0, 1)
        }
        eprintln!("{name} {geometry:?}");
    }
    if std::env::args().any(|arg| arg == "--follow-up") {
        latency::run(&mut gpu);
        crossover::run(&mut gpu);
        confirm(&mut gpu);
        return;
    }
    micro::run(&mut gpu);
    mixed(&mut gpu);
    maps::run(&mut gpu);
    let mut shapes = Vec::new();
    for n in [16, 20, 22, 24] {
        for b in [1, 2, 4, 16, 64] {
            if b == 2 && n > 20 {
                continue;
            }
            // Include the oracle and its comparison copy in the safety budget.
            let s = (8usize * b) << n;
            let (_, max, working) = gpu.device_info();
            if s > max || s > 128 << 20 || 3 * s > working as usize {
                eprintln!("excluded n{n} b{b} S={s}");
                continue;
            }
            if timed || (n == 16 && b == 4) {
                shapes.push((n, b))
            }
        }
    }
    if reverse() {
        shapes.reverse()
    }
    for (n, b) in shapes {
        gpu.clear();
        let mut inputs = Inputs::new(42);
        let tables: Vec<_> = (0..b)
            .map(|_| Table::from_evaluations(inputs.table(1 << n, binary64)).unwrap())
            .collect();
        let point = inputs.table(n, quadratic128);
        if reverse() {
            eval::run(&mut gpu, n, b, &tables, &point)
        }
        folds(&mut gpu, n, b, &tables, point[0]);
        if !reverse() {
            eval::run(&mut gpu, n, b, &tables, &point)
        }
        eprintln!("checked n{n} b{b}");
    }
}

fn initial_shape(n: usize, b: usize) -> bool {
    n <= 20 && b <= 4
}

// Isolate the two Rust boundary copies from the synchronous kernel.
fn transfers(
    gpu: &mut MetalContext,
    tables: &[Table<Binary64>],
    expected: &[Table<Quadratic128>],
    r: Quadratic128,
    s: usize,
    prefix: &str,
) {
    gpu.clear();
    let ctx = RefCell::new(&mut *gpu);
    let output = RefCell::new(None);
    for mode in ["pack_alloc", "pack_reuse"] {
        measure(
            &format!("{prefix}/{mode}"),
            2 * s,
            || {
                let mut gpu = ctx.borrow_mut();
                if mode == "pack_alloc" {
                    gpu.clear();
                }
                output.replace(Some(gpu.pack(black_box(tables)).unwrap()));
                ((), None)
            },
            |_| {
                let mut gpu = ctx.borrow_mut();
                let input = output.take().unwrap();
                assert_eq!(gpu.read(&input).unwrap(), tables);
                gpu.release(input).unwrap();
            },
        );
    }
    let input = gpu.pack(tables).unwrap();
    let out = gpu.fold_ext_owned(input, r).unwrap().unwrap();
    measure(
        &format!("{prefix}/read"),
        3 * s,
        || (gpu.read(&out).unwrap(), None),
        |result| assert_eq!(result, expected),
    );
}

// Retest both sides of the resident crossover and the original four-table
// storage control in each direction without pooling separate implementations.
fn confirm(gpu: &mut MetalContext) {
    let mut shapes = [
        (16, 8),
        (16, 16),
        (16, 32),
        (16, 64),
        (18, 1),
        (19, 1),
        (20, 1),
        (20, 2),
        (20, 4),
        (21, 1),
        (22, 1),
        (24, 1),
    ];
    if reverse() {
        shapes.reverse()
    }
    for (n, b) in shapes {
        if smoke() && (n, b) != (20, 1) {
            continue;
        }
        let mut inputs = Inputs::new(42);
        let tables: Vec<_> = (0..b)
            .map(|_| Table::from_evaluations(inputs.table(1 << n, binary64)).unwrap())
            .collect();
        let point = inputs.table(n, quadratic128);
        eval::run(gpu, n, b, &tables, &point);
        if matches!((n, b), (20, 1) | (20, 4) | (22, 1) | (24, 1)) {
            let s = (8 * b) << n;
            let mut paths = ["cleared", "direct"];
            if reverse() {
                paths.reverse()
            }
            for path in paths {
                gpu.clear();
                let ctx = RefCell::new(&mut *gpu);
                let out = RefCell::new(None);
                measure(
                    &format!("pack/n{n}/b{b}/{path}"),
                    2 * s,
                    || {
                        let mut gpu = ctx.borrow_mut();
                        let batch = if path == "direct" {
                            gpu.pack(black_box(&tables))
                        } else {
                            gpu.populate(b, 1 << n, |index, row| {
                                for (dst, x) in
                                    row.iter_mut().zip(black_box(&tables)[index].evaluations())
                                {
                                    *dst = x.to_bits();
                                }
                            })
                        }
                        .unwrap();
                        out.replace(Some(batch));
                        ((), None)
                    },
                    |_| {
                        let batch = out.take().unwrap();
                        let mut gpu = ctx.borrow_mut();
                        assert_eq!(gpu.read(&batch).unwrap(), tables);
                        gpu.release(batch).unwrap();
                    },
                );
            }
        }
        gpu.clear();
    }
}
