//! Paired whole-proof timing. Invoked separately from Criterion by benches/interleaved.py.

use std::{collections::BTreeSet, env, hint::black_box, time::Instant};

use crate::{Engine, Fixture, Instance, Q, WORKLOADS, initial_claim, selector, stream};
use kyet_sumcheck::Direct;

const MIN_NS: u128 = 1_000_000;
const REPEATS: usize = 10;

#[derive(Clone, Copy)]
enum Path {
    Dense(Engine),
    Packed(usize),
    Selector,
}

impl Path {
    fn checked<'a>(self, f: &'a Fixture) -> Instance<'a> {
        let engine = match self {
            Self::Dense(engine) => engine,
            Self::Packed(_) | Self::Selector => Engine::Reference,
        };
        let x = Instance::checked(f, engine, false);
        match self {
            Self::Dense(_) => {}
            Self::Packed(delay) => {
                let packed = stream::pack(f);
                let sources = stream::sources(f, &packed);
                stream::run::<true>(&x, &sources, delay, None);
            }
            Self::Selector => selector::validate(f, &x),
        }
        x
    }

    // Match the total stage for every arm, including packing and claim acquisition.
    fn proof(self, f: &Fixture, x: &Instance<'_>) -> Q {
        match self {
            Self::Dense(engine) => {
                let sum = if engine.prepares() {
                    black_box(x.sum)
                } else {
                    initial_claim(x.circuit, x.point.len(), black_box(&x.tables)).unwrap()
                };
                x.proof(sum)
            }
            Self::Packed(delay) => {
                let packed = stream::pack(black_box(f));
                let sources = stream::sources(f, &packed);
                stream::run::<false>(x, &sources, delay, None)
            }
            Self::Selector => selector::fast(f, x),
        }
    }
}

// One clock per block. Check for completion after geometrically growing
// chunks of whole proofs, including all short initial chunks in the sample.
fn block(proof: &impl Fn() -> Q) -> (u64, u128) {
    let start = Instant::now();
    let mut total = 0u64;
    let mut chunk = 1u64;
    loop {
        for _ in 0..chunk {
            black_box(proof());
        }
        total += chunk;
        let ns = start.elapsed().as_nanos();
        if ns >= MIN_NS {
            return (total, ns);
        }
        chunk *= 2;
    }
}

fn measure(id: &str, a: impl Fn() -> Q, b: impl Fn() -> Q) {
    // All validation and one untimed invocation per arm precede sampling.
    assert_eq!(a(), b(), "{id}");
    let mut rows = Vec::with_capacity(REPEATS * 2);
    for repeat in 0..REPEATS {
        let mut orders = ["ABBA", "BAAB"];
        if repeat % 2 == 1 {
            orders.reverse();
        }
        for order in orders {
            let mut raw = [(0, 0); 4];
            for (slot, arm) in raw.iter_mut().zip(order.bytes()) {
                *slot = if arm == b'A' { block(&a) } else { block(&b) };
            }
            rows.push((repeat, order, raw));
        }
    }
    // Keep formatting, output and the reader process outside all timed blocks.
    for (repeat, order, [(i0, t0), (i1, t1), (i2, t2), (i3, t3)]) in rows {
        println!("{id}\t{repeat}\t{order}\t{i0}\t{t0}\t{i1}\t{t1}\t{i2}\t{t2}\t{i3}\t{t3}");
    }
}

fn cases(mut emit: impl FnMut(&str, &str, usize, Path, Path)) {
    use Path::Dense;
    let reference = Dense(Engine::Reference);
    let default = Dense(Engine::Default);
    let prepared = Dense(Engine::Prepared);
    for &name in WORKLOADS {
        for n in [8, 12, 16, 18] {
            if n == 18 && name != "mixed10" {
                continue;
            }
            let mut pair = |suffix: &str, a, b| {
                emit(&format!("{name}/{n}/{suffix}"), name, n, a, b);
            };
            pair("reference/default", reference, default);
            pair("default/default", default, default);
            pair("reference/prepared", reference, prepared);
            pair("default/prepared", default, prepared);
            if matches!(
                name,
                "product" | "square" | "unused" | "cubic" | "mixed" | "permuted" | "extension"
            ) {
                for (id, method) in [
                    ("scalar", Direct::Scalar),
                    ("deferred", Direct::Deferred),
                    ("simd", Direct::Simd),
                ] {
                    pair(
                        &format!("prepared/{id}_prepare"),
                        prepared,
                        Dense(Engine::Direct(method, false, true)),
                    );
                }
            }
            #[cfg(feature = "parallel")]
            for count in [2, 4, 8] {
                pair(
                    &format!("prepared/prepared{count}"),
                    prepared,
                    Dense(Engine::Workers {
                        count,
                        cutoff: 2048,
                        prepare: true,
                    }),
                );
            }
            if name == "mixed10" {
                pair("prepared/selector", prepared, Path::Selector);
                for (mode, delay) in [("packed", 0), ("delay2", 2), ("delay4", 4), ("stream", n)] {
                    emit(
                        &format!("stream10/{n}/reference/{mode}"),
                        name,
                        n,
                        reference,
                        Path::Packed(delay),
                    );
                }
            }
        }
    }
}

/// Lists, validates or measures the exact whole-proof pairs selected by the wrapper.
pub fn run() {
    let list = env::args().any(|arg| arg == "--list");
    let test = env::args().any(|arg| arg == "--test");
    let filter = env::var("KYET_PAIR_CASES").unwrap_or_default();
    let mut selected: BTreeSet<_> = filter.lines().collect();
    let all = selected.is_empty();
    assert!(
        list || test || !all,
        "use benches/interleaved.py to record a clean paired run"
    );
    if !list && !test {
        println!("case\trepeat\torder\tit0\tns0\tit1\tns1\tit2\tns2\tit3\tns3");
    }
    cases(|id, name, n, a, b| {
        if !all && !selected.remove(id) {
            return;
        }
        if list {
            println!("{id}");
            return;
        }
        let f = Fixture::new(name, n);
        let x = a.checked(&f);
        let y = b.checked(&f);
        let first = || a.proof(&f, &x);
        let second = || b.proof(&f, &y);
        if test {
            assert_eq!(first(), second(), "{id}");
            println!("{id}");
        } else {
            measure(id, first, second);
        }
    });
    assert!(selected.is_empty(), "some requested cases were unavailable");
}
