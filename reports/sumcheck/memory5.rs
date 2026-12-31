//! Requested-heap accounting for the circuit benchmark. Build with rustc
//! --edition=2024 -O and --extern for the three workspace rlibs.
//! Fixture data, the full reference trace and tensor-weight openings are
//! live before sampling. The process is single-threaded. Allocation calls
//! include successful reallocations, which replace the previous request.
//! This excludes allocator overhead, physical copies, stacks and process RSS.
#![deny(unsafe_op_in_unsafe_fn)]

use std::{
    alloc::{GlobalAlloc, Layout, System},
    hint::black_box,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
};

use graph::{K, NAMES, circuit, stats};
use kyet_field::{Binary64, F2, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{
    Circuit, CircuitOptions, CircuitPlan, Prover, RoundPolynomial, Table, Verifier, initial_claim,
};

#[path = "../../crates/sumcheck/benches/circuits/graph.rs"]
mod graph;
#[path = "../../crates/sumcheck/benches/circuits/holdout.rs"]
mod holdout;

// Counters from crates/sumcheck/benches/heap/heap.rs.
struct Counted;

#[global_allocator]
static HEAP: Counted = Counted;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);
static REQUESTED: AtomicUsize = AtomicUsize::new(0);
static INVALID: AtomicBool = AtomicBool::new(false);

// Never panic, format, allocate or take a lock in an allocator callback.
fn add(counter: &AtomicUsize, bytes: usize) -> usize {
    let old = counter.fetch_add(bytes, Relaxed);
    let new = old.wrapping_add(bytes);
    if new < old {
        INVALID.store(true, Relaxed);
    }
    new
}

fn release(bytes: usize) {
    if LIVE.fetch_sub(bytes, Relaxed) < bytes {
        INVALID.store(true, Relaxed);
    }
}

fn request(bytes: usize) {
    add(&CALLS, 1);
    add(&REQUESTED, bytes);
    PEAK.fetch_max(add(&LIVE, bytes), Relaxed);
}

// SAFETY: Forward unchanged arguments to System, return its exact pointers,
// and access only atomic counters. No pointer is dereferenced or retained.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: The caller guarantees a valid nonzero allocation layout.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            request(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: The same valid layout is forwarded to the zeroing allocator.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            request(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: System owns the caller's live pointer with this exact layout.
        unsafe { System.dealloc(ptr, layout) };
        release(layout.size());
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: Forward the live allocation, original layout and valid new size.
        let next = unsafe { System.realloc(ptr, layout, size) };
        if !next.is_null() {
            release(layout.size());
            add(&REALLOCS, 1);
            request(size);
        }
        next
    }
}

// The same generator as benches/common/mod.rs, without Criterion.
const SEED: u64 = 0x323d_4cb1_2900_09ae;
struct Inputs(u64);

impl Inputs {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn word(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut word = self.0;
        word = (word ^ (word >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        word = (word ^ (word >> 27)).wrapping_mul(0x94d049bb133111eb);
        word ^ (word >> 31)
    }

    fn table<T>(&mut self, len: usize, mut sample: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..len).map(|_| sample(self)).collect()
    }
}

fn binary64(inputs: &mut Inputs) -> Binary64 {
    Binary64::from_bits(inputs.word()).unwrap()
}

fn quadratic128(inputs: &mut Inputs) -> Q {
    Q::new(binary64(inputs), binary64(inputs))
}

// Replay the circuit benchmark, comparing full messages even during measurement.
struct Proof<'a> {
    c: &'a Circuit<Q>,
    inputs: &'a [Table<'a>],
    point: &'a [Q],
    openings: Vec<Q>,
    sum: Q,
    trace: Vec<RoundPolynomial<Q>>,
}

impl<'a> Proof<'a> {
    fn new(c: &'a Circuit<Q>, inputs: &'a [Table<'a>], point: &'a [Q]) -> Self {
        let n = point.len();
        // Tensor weights on the original cube, independent of any compiled folds.
        let mut weights = vec![Q::ONE; 1 << n];
        for (i, &r) in point.iter().enumerate() {
            for (j, w) in weights.iter_mut().enumerate() {
                *w *= if j & (1 << i) == 0 { Q::ONE + r } else { r };
            }
        }
        let openings: Vec<_> = inputs
            .iter()
            .map(|t| {
                weights
                    .iter()
                    .enumerate()
                    .fold(Q::ZERO, |s, (i, &w)| s + t.value(i) * w)
            })
            .collect();
        let sum = initial_claim(c, n, inputs).unwrap();
        let mut p = Prover::reference(c, n, inputs).unwrap();
        let mut trace = Vec::new();
        for &r in point {
            trace.push(p.round_polynomial().unwrap());
            p.bind(r).unwrap();
        }
        assert_eq!(p.finish().unwrap(), openings);
        Self {
            c,
            inputs,
            point,
            openings,
            sum,
            trace,
        }
    }
}

macro_rules! play {
    ($proof:expr, $prepared:expr) => {{
        let x = $proof;
        let (s, mut p) = $prepared;
        assert_eq!(s, x.sum);
        let mut v = Verifier::new(x.c, x.point.len(), s).unwrap();
        for (i, &r) in x.point.iter().enumerate() {
            let g = p.round_polynomial().unwrap();
            assert_eq!(g, x.trace[i]);
            v.receive_round(g).unwrap();
            let r = black_box(r);
            v.bind(r).unwrap();
            p.bind(r).unwrap();
        }
        assert_eq!(p.finish().unwrap(), x.openings);
        let terminal = v.finish().unwrap();
        assert_eq!(terminal.point, x.point);
        terminal.check(x.c, black_box(&x.openings)).unwrap();
        terminal.value
    }};
}

struct Sample {
    base: usize,
    peak: usize,
    retained: usize,
    calls: usize,
    reallocs: usize,
    bytes: usize,
}

// Keep the result alive so plan storage is the proof's starting point.
fn measure<T>(run: impl FnOnce() -> T) -> (T, Sample) {
    let base = LIVE.load(Relaxed);
    PEAK.store(base, Relaxed);
    CALLS.store(0, Relaxed);
    REALLOCS.store(0, Relaxed);
    REQUESTED.store(0, Relaxed);
    let result = black_box(run());
    assert!(
        !INVALID.load(Relaxed),
        "allocator counter overflow or underflow"
    );
    let sample = Sample {
        base,
        peak: PEAK.load(Relaxed).checked_sub(base).unwrap(),
        retained: LIVE.load(Relaxed).checked_sub(base).unwrap(),
        calls: CALLS.load(Relaxed),
        reallocs: REALLOCS.load(Relaxed),
        bytes: REQUESTED.load(Relaxed),
    };
    assert!(sample.retained <= sample.peak && sample.peak <= sample.bytes);
    assert!(sample.calls >= sample.reallocs);
    (result, sample)
}

fn options(mask: u8) -> CircuitOptions {
    CircuitOptions {
        cse: mask & 1 != 0,
        commute: mask & 2 != 0,
        factor: mask & 4 != 0,
        simplify: mask & 8 != 0,
        cost: mask & 16 != 0,
        // Bit 7 inverts the formerly shared filter for affine columns.
        materialize_cost: (mask & 16 != 0) ^ (mask & 128 != 0),
        demand: mask & 32 != 0,
        materialize: mask & 64 != 0,
    }
}

fn probe(x: &Proof<'_>, name: &str, w: usize, mask: Option<u8>) {
    let n = x.point.len();
    let (plan, build) =
        measure(|| mask.map(|m| CircuitPlan::new(black_box(x.c), n, options(m)).unwrap()));
    let (_, proof) = measure(|| {
        let inputs = black_box(x.inputs);
        match &plan {
            Some(plan) => play!(x, plan.prepare(inputs).unwrap()),
            None => play!(x, Prover::prepare(x.c, n, inputs).unwrap()),
        }
    });
    drop(plan);
    let end = LIVE.load(Relaxed);
    assert!(!INVALID.load(Relaxed));
    assert_eq!(proof.base, build.base + build.retained);
    assert_eq!(proof.retained, 0);
    assert_eq!(
        end, build.base,
        "unbalanced requests for {name}/{w}/{mask:?}"
    );
    assert!(proof.peak > 0 && proof.calls > 0);
    if mask.is_none() {
        assert_eq!(build.calls, 0);
    }

    // The setup high-water mark and proof temporaries never coexist.
    let peak = build.peak.max(build.retained + proof.peak);
    let mode = mask.map_or_else(|| String::from("ordinary"), |m| m.to_string());
    let input = (1 << n) * (K / 3) * (size_of::<F2>() + size_of::<Binary64>() + size_of::<Q>());
    let [g, live, depth, fan] = stats(x.c);
    let d = x.c.degree_bound();
    println!(
        "{name}\t{w}\t{n}\t{mode}\t{g}\t{live}\t{d}\t{depth}\t{fan}\t{input}\t{}\t\
         {}\t{}\t{}\t{}\t{}\t\
         {}\t{}\t{}\t{}\t\
         {peak}\t{}\t{}\t{}\t{end}",
        build.base,
        build.peak,
        build.retained,
        build.calls,
        build.reallocs,
        build.bytes,
        proof.peak,
        proof.calls,
        proof.reallocs,
        proof.bytes,
        build.calls + proof.calls,
        build.reallocs + proof.reallocs,
        build.bytes + proof.bytes,
    );
}

fn main() {
    println!(
        "shape\tw\tn\tmask\tgates\tlive_gates\tdegree\tdepth\tfanout\tinput_bytes\tbaseline_live_bytes\t\
         plan_peak_extra_bytes\tplan_retained_bytes\tplan_allocation_calls\tplan_realloc_calls\tplan_requested_bytes\t\
         proof_peak_extra_bytes\tproof_allocation_calls\tproof_realloc_calls\tproof_requested_bytes\t\
         peak_extra_bytes\tallocation_calls\trealloc_calls\trequested_bytes\tend_live_bytes"
    );
    let testing = std::env::args().nth(1).is_some_and(|s| s == "--holdout");
    let scales = if testing {
        [(128, 12), (32, 16)]
    } else {
        [(32, 9), (128, 7)]
    };
    for (w, n) in scales {
        for name in NAMES {
            let c = circuit(name, w);
            let mut rng = Inputs::new(if testing { 0x7a21_6435_ccc1_e98b } else { SEED });
            let bits: Vec<_> = (0..K / 3)
                .map(|_| {
                    Mle::from_evaluations(rng.table(1 << n, |r| F2::from(r.word() & 1 == 1)))
                        .unwrap()
                })
                .collect();
            let bases: Vec<_> = (0..K / 3)
                .map(|_| Mle::from_evaluations(rng.table(1 << n, binary64)).unwrap())
                .collect();
            let ext: Vec<_> = (0..K / 3)
                .map(|_| Mle::from_evaluations(rng.table(1 << n, quadratic128)).unwrap())
                .collect();
            let tables: Vec<_> = (0..K / 3)
                .flat_map(|i| {
                    [
                        Table::Base(&bases[i]),
                        Table::Extension(&ext[i]),
                        Table::Bit(&bits[i]),
                    ]
                })
                .collect();
            let point = rng.table(n, quadratic128);
            let x = Proof::new(&c, &tables, &point);
            probe(&x, name, w, None);
            if testing {
                let (cold, hot) = holdout::held_out(name);
                probe(&x, name, w, Some(cold));
                if hot != cold {
                    probe(&x, name, w, Some(hot));
                }
            } else {
                for mask in 0..=u8::MAX {
                    probe(&x, name, w, Some(mask));
                }
            }
        }
    }
}
